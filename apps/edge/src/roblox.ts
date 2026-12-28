// R9324004: who a Roblox player is, for Amplify. Amplify wants an address for every account and Roblox names
// none, so Amplify asks here instead of Roblox: this asks Roblox, and adds an address that can get no mail.

import { AUTH_PLACEHOLDER_EMAIL_DOMAIN } from "../../web/src/wire/serverConfig.ts";
import { SECURITY_HEADERS, type ServerSettings } from "./routing.ts";

/** `infra/amplify/amplify.jsonc`'s `userInfoUrl`. Staging's Access lets this one path through (`infra/cloudflare.json`). */
export const ROBLOX_PROFILE_PATH = "/api/auth/roblox-profile";

export const ROBLOX_USERINFO_URL = "https://apis.roblox.com/oauth/v1/userinfo";
export const ROBLOX_TIMEOUT_MS = 10_000;

/** How many times one address may have the Worker ask Roblox in `ROBLOX_PROFILE_WINDOW_MS`. */
export const ROBLOX_PROFILE_REQUESTS_PER_ADDRESS = 10;
/** The window of the per-address allowance, in milliseconds. */
export const ROBLOX_PROFILE_WINDOW_MS = 10 * 60 * 1000;

/** One address's Roblox calls inside the window, oldest first. Best-effort per isolate. */
const profileHitsByAddress = new Map<string, number[]>();

/** The hits of `address` still inside the window, pruning older ones and emptied keys. */
function recentProfileHits(address: string, now: number): number[] {
  const hits = (profileHitsByAddress.get(address) ?? []).filter((at) => at > now - ROBLOX_PROFILE_WINDOW_MS);
  if (hits.length === 0) profileHitsByAddress.delete(address);
  else profileHitsByAddress.set(address, hits);
  return hits;
}

/** Keeps this use of the key apart from the seals it is for. */
const PLACEHOLDER_LABEL = "jackioh:roblox-placeholder:";
/** 128 bits, in hex. With an id it stays under an address's 64 characters before the `@`. */
const PLACEHOLDER_HASH_LENGTH = 32;
const BEARER = /^Bearer [\w.~+/=-]{1,8192}$/iu;
const ROBLOX_ID = /^\d{1,20}$/u;

function answer(body: unknown, status: number): Response {
  return Response.json(body, { status, headers: { ...SECURITY_HEADERS, "Cache-Control": "no-store" } });
}

/** The same for a player every time, and no one can work it out from the id to sign up with it first. */
export async function placeholderAddress(id: string, secret: string): Promise<string> {
  const text = new TextEncoder();
  const key = await crypto.subtle.importKey("raw", text.encode(secret), { name: "HMAC", hash: "SHA-256" }, false, [
    "sign",
  ]);
  const mac = new Uint8Array(await crypto.subtle.sign("HMAC", key, text.encode(PLACEHOLDER_LABEL + id)));
  const hash = Array.from(mac, (byte) => byte.toString(16).padStart(2, "0")).join("");
  return `${id}.${hash.slice(0, PLACEHOLDER_HASH_LENGTH)}@${AUTH_PLACEHOLDER_EMAIL_DOMAIN}`;
}

/** Whether this site signs in with Amplify, which alone asks. */
export function answersRobloxProfile(env: ServerSettings): boolean {
  return Boolean(env.AMPLIFY_BACKEND_URL) && Boolean(env.ENGINE_SECRET_KEY);
}

export async function robloxProfile(request: Request, env: ServerSettings): Promise<Response> {
  if (request.method !== "GET") {
    const refusal = answer({ error: "method_not_allowed" }, 405);
    refusal.headers.set("Allow", "GET");
    return refusal;
  }
  const authorization = request.headers.get("Authorization") ?? "";
  if (!BEARER.test(authorization)) return answer({ error: "unauthorized" }, 401);
  // The connecting address Cloudflare saw; a caller picking another header must not pick its bucket.
  // Missing (unit tests, never production) counts against one shared bucket: fail closed.
  const address = request.headers.get("CF-Connecting-IP") ?? "unknown";
  const now = Date.now();
  const hits = recentProfileHits(address, now);
  if (hits.length >= ROBLOX_PROFILE_REQUESTS_PER_ADDRESS) {
    const waitMs = (hits[0] ?? now) + ROBLOX_PROFILE_WINDOW_MS - now;
    const refusal = answer({ error: "rate_limited" }, 429);
    // Whole seconds, rounded up, like the server's R192 refusals.
    refusal.headers.set("Retry-After", `${Math.ceil(waitMs / 1000)}`);
    return refusal;
  }
  hits.push(now);
  profileHitsByAddress.set(address, hits);
  let profile: Record<string, unknown>;
  try {
    const asked = await fetch(ROBLOX_USERINFO_URL, {
      headers: { Authorization: authorization },
      signal: AbortSignal.timeout(ROBLOX_TIMEOUT_MS),
    });
    if (asked.status === 401 || asked.status === 403) return answer({ error: "unauthorized" }, 401);
    if (!asked.ok) throw new Error(`status ${asked.status}`);
    profile = await asked.json();
  } catch (error) {
    // Never the token, nor what Roblox said of the player.
    console.warn("roblox.profile_failed", error instanceof Error ? error.message : "unknown");
    return answer({ error: "unavailable" }, 502);
  }
  const id = profile.sub;
  if (typeof id !== "string" || !ROBLOX_ID.test(id)) {
    console.warn("roblox.profile_failed", "no player id");
    return answer({ error: "unavailable" }, 502);
  }
  const name = profile.preferred_username;
  return answer(
    {
      // Amplify's library reads `id`, and fails the sign-in on `sub` alone.
      id,
      sub: id,
      name: typeof name === "string" && name !== "" ? name : id,
      email: await placeholderAddress(id, env.ENGINE_SECRET_KEY ?? ""),
      email_verified: false,
    },
    200,
  );
}
