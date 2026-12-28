// R9324004: who a Roblox player is, for Amplify. Amplify wants an address for every account and Roblox names
// none, so Amplify asks here instead of Roblox: this asks Roblox, and adds an address that can get no mail.

import { AUTH_PLACEHOLDER_EMAIL_DOMAIN, IPV6_RATE_LIMIT_PREFIX_BITS } from "../../web/src/wire/serverConfig.ts";
import { SECURITY_HEADERS, type ServerSettings } from "./routing.ts";

/** `infra/amplify/amplify.jsonc`'s `userInfoUrl`. Staging's Access lets this one path through (`infra/cloudflare.json`). */
export const ROBLOX_PROFILE_PATH = "/api/auth/roblox-profile";

export const ROBLOX_USERINFO_URL = "https://apis.roblox.com/oauth/v1/userinfo";
export const ROBLOX_TIMEOUT_MS = 10_000;

/**
 * How many tokens Roblox may refuse from one address in `ROBLOX_PROFILE_WINDOW_MS` before the address waits.
 * Only refusals count: Amplify asks for every player from its own few addresses, always with a token Roblox
 * just issued, so a limit on all of an address's calls would refuse real sign-ins. A call Roblox has yet to
 * answer holds a place among them until it does, or calls sent at once would all pass before one counted.
 */
export const ROBLOX_PROFILE_REFUSALS_PER_ADDRESS = 10;
/** How many times one token may have the Worker ask Roblox in `ROBLOX_PROFILE_WINDOW_MS`. A sign-in asks once. */
export const ROBLOX_PROFILE_CALLS_PER_TOKEN = 10;
/** The window of both allowances, in milliseconds. */
export const ROBLOX_PROFILE_WINDOW_MS = 10 * 60 * 1000;

/** Each key's hits, oldest first, with the key hit longest ago first. Best-effort: each isolate counts its own. */
type Hits = Map<string, number[]>;
const refusalsByAddress: Hits = new Map();
/** How many calls from each address Roblox has yet to answer. */
const askingByAddress = new Map<string, number>();
/** Keyed by the token's hash, never the token. It holds counts alone, never an answer. */
const callsByToken: Hits = new Map();

const IPV6_GROUPS = 8;
const IPV6_BITS = 128n;
/** What an IPv4-mapped IPv6 address (`::ffff:192.0.2.1`) holds above its IPv4 address's 32 bits. */
const IPV4_MAPPED_PREFIX = 0xffffn;

/**
 * R190: the key an address is counted under, as the server's `rate_limit_address`. An IPv6 host holds a whole
 * network, so it counts by its first `IPV6_RATE_LIMIT_PREFIX_BITS` bits, or each request could be a new address.
 */
function addressKey(address: string): string {
  if (!address.includes(":")) return address;
  let host: string;
  try {
    // The parser writes every spelling of an address one way: lower-case hex groups, one `::` at most.
    host = new URL(`http://[${address}]/`).hostname.slice(1, -1);
  } catch {
    return address;
  }
  const [head = [], tail = []] = host.split("::").map((side) => side.split(":").filter((group) => group !== ""));
  const zeros = Array<string>(IPV6_GROUPS - head.length - tail.length).fill("0");
  const bits = [...head, ...zeros, ...tail].reduce((read, group) => (read << 16n) | BigInt(`0x${group}`), 0n);
  if (bits >> 32n === IPV4_MAPPED_PREFIX) {
    return [24n, 16n, 8n, 0n].map((shift) => `${(bits >> shift) & 0xffn}`).join(".");
  }
  const network = bits >> (IPV6_BITS - BigInt(IPV6_RATE_LIMIT_PREFIX_BITS));
  return `${network.toString(16)}/${IPV6_RATE_LIMIT_PREFIX_BITS}`;
}

function hit(hits: Hits, key: string, now: number): void {
  const cutoff = now - ROBLOX_PROFILE_WINDOW_MS;
  const recent = (hits.get(key) ?? []).filter((at) => at > cutoff);
  // Set anew, the key goes last, so the keys with nothing left in the window are all at the front.
  hits.delete(key);
  hits.set(key, [...recent, now]);
  for (const [old, times] of hits) {
    if ((times.at(-1) ?? 0) > cutoff) break;
    hits.delete(old);
  }
}

/** How long until `key` has fewer than `limit` hits in the window: 0 when it has already. */
function waitMs(hits: Hits, key: string, limit: number, now: number): number {
  const blocking = hits.get(key)?.at(-limit);
  return blocking === undefined ? 0 : Math.max(0, blocking + ROBLOX_PROFILE_WINDOW_MS - now);
}

/** How long `address` waits: for its refusals to leave the window, or for the calls that hold its last places. */
function addressWaitMs(address: string, now: number): number {
  const wait = waitMs(refusalsByAddress, address, ROBLOX_PROFILE_REFUSALS_PER_ADDRESS, now);
  if (wait > 0) return wait;
  const places = ROBLOX_PROFILE_REFUSALS_PER_ADDRESS - (askingByAddress.get(address) ?? 0);
  // Every call in flight is over by its timeout.
  return places <= 0 || waitMs(refusalsByAddress, address, places, now) > 0 ? ROBLOX_TIMEOUT_MS : 0;
}

function holdPlace(address: string): void {
  askingByAddress.set(address, (askingByAddress.get(address) ?? 0) + 1);
}

function releasePlace(address: string): void {
  const left = (askingByAddress.get(address) ?? 0) - 1;
  if (left > 0) askingByAddress.set(address, left);
  else askingByAddress.delete(address);
}

function rateLimited(wait: number): Response {
  const refusal = answer({ error: "rate_limited" }, 429);
  // Whole seconds, rounded up, like the server's R192 refusals.
  refusal.headers.set("Retry-After", `${Math.ceil(wait / 1000)}`);
  return refusal;
}

function hex(bytes: ArrayBuffer): string {
  return Array.from(new Uint8Array(bytes), (byte) => byte.toString(16).padStart(2, "0")).join("");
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
  const hash = hex(await crypto.subtle.sign("HMAC", key, text.encode(PLACEHOLDER_LABEL + id)));
  return `${id}.${hash.slice(0, PLACEHOLDER_HASH_LENGTH)}@${AUTH_PLACEHOLDER_EMAIL_DOMAIN}`;
}

/** Whether this site signs in with Amplify, which alone asks. */
export function answersRobloxProfile(env: ServerSettings): boolean {
  return Boolean(env.AMPLIFY_BACKEND_URL) && Boolean(env.ENGINE_SECRET_KEY);
}

/** The caller keeps this running to its end (`waitUntil`), so a caller who hangs up is still counted. */
export async function robloxProfile(request: Request, env: ServerSettings): Promise<Response> {
  if (request.method !== "GET") {
    const refusal = answer({ error: "method_not_allowed" }, 405);
    refusal.headers.set("Allow", "GET");
    return refusal;
  }
  const authorization = request.headers.get("Authorization") ?? "";
  if (!BEARER.test(authorization)) return answer({ error: "unauthorized" }, 401);
  // The token without its scheme, whose letter case a caller may vary.
  const token = new TextEncoder().encode(authorization.slice("Bearer ".length));
  const tokenHash = hex(await crypto.subtle.digest("SHA-256", token));
  // The address Cloudflare saw, which a caller cannot choose. Without one (tests), all share one allowance.
  const address = addressKey(request.headers.get("CF-Connecting-IP") ?? "unknown");
  const now = Date.now();
  const wait = Math.max(
    addressWaitMs(address, now),
    waitMs(callsByToken, tokenHash, ROBLOX_PROFILE_CALLS_PER_TOKEN, now),
  );
  if (wait > 0) return rateLimited(wait);
  // Nothing is awaited between the check and here, so no other call passes on the place this one takes.
  hit(callsByToken, tokenHash, now);
  holdPlace(address);
  let profile: Record<string, unknown>;
  try {
    const asked = await fetch(ROBLOX_USERINFO_URL, {
      headers: { Authorization: authorization },
      signal: AbortSignal.timeout(ROBLOX_TIMEOUT_MS),
    });
    if (asked.status === 401 || asked.status === 403) {
      hit(refusalsByAddress, address, Date.now());
      return answer({ error: "unauthorized" }, 401);
    }
    if (!asked.ok) throw new Error(`status ${asked.status}`);
    profile = await asked.json();
  } catch (error) {
    // Never the token, nor what Roblox said of the player.
    console.warn("roblox.profile_failed", error instanceof Error ? error.message : "unknown");
    return answer({ error: "unavailable" }, 502);
  } finally {
    releasePlace(address);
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
