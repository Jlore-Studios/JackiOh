import { afterEach, describe, expect, it, vi } from "vitest";

import { AUTH_PLACEHOLDER_EMAIL_DOMAIN } from "../../web/src/wire/serverConfig.ts";
import {
  ROBLOX_PROFILE_PATH,
  ROBLOX_PROFILE_REQUESTS_PER_ADDRESS,
  ROBLOX_PROFILE_WINDOW_MS,
  ROBLOX_USERINFO_URL,
  answersRobloxProfile,
  placeholderAddress,
  robloxProfile,
} from "./roblox.ts";
import { SECURITY_HEADERS } from "./routing.ts";
import { SERVER_ROUTE_TABLE } from "./serverRoutes.ts";

const ENV = { AMPLIFY_BACKEND_URL: "https://backend.example.test", ENGINE_SECRET_KEY: "a key" };
const PLAYER = { sub: "12345", name: "Display", preferred_username: "Builderman", picture: "https://x.test/p.png" };

const TOKEN = "Bearer roblox-token";
// The per-address allowance counts every allowed call, so the older tests share one address of their
// own and each allowance test below takes an address no other test touches.
const ask = (
  init: RequestInit = { headers: { Authorization: TOKEN } },
  address = "198.51.100.7",
): Promise<Response> => {
  const headers = new Headers(init.headers);
  headers.set("CF-Connecting-IP", address);
  return robloxProfile(new Request(`https://jackioh.example.test${ROBLOX_PROFILE_PATH}`, { ...init, headers }), ENV);
};

function roblox(answer: () => Response | Promise<Response>) {
  const fetched = vi.fn<(url: string, init: RequestInit) => Promise<Response>>(async () => answer());
  vi.stubGlobal("fetch", fetched);
  return fetched;
}

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("R9324004 a Roblox player's profile, for Amplify", () => {
  it("R9324004 asks Roblox with the player's own token, and adds an unconfirmed address that gets no mail", async () => {
    const fetched = roblox(() => Response.json(PLAYER));
    const answer = await ask();
    expect(answer.status).toBe(200);
    expect(answer.headers.get("Cache-Control")).toBe("no-store");
    expect(await answer.json()).toEqual({
      id: "12345",
      sub: "12345",
      name: "Builderman",
      email: await placeholderAddress("12345", ENV.ENGINE_SECRET_KEY),
      email_verified: false,
    });
    expect(fetched.mock.calls[0]?.[0]).toBe(ROBLOX_USERINFO_URL);
    expect(fetched.mock.calls[0]?.[1].headers).toEqual({ Authorization: "Bearer roblox-token" });
  });

  it("R9324004 gives a player one address every time, which their id alone does not tell", async () => {
    const address = await placeholderAddress("12345", "a key");
    expect(address).toMatch(/^12345\.[0-9a-f]{32}@/u);
    expect(address.endsWith(`@${AUTH_PLACEHOLDER_EMAIL_DOMAIN}`)).toBe(true);
    expect(AUTH_PLACEHOLDER_EMAIL_DOMAIN).toMatch(/\.invalid$/u);
    expect(await placeholderAddress("12345", "a key")).toBe(address);
    expect(await placeholderAddress("12345", "another key")).not.toBe(address);
    expect(await placeholderAddress("12346", "a key")).not.toBe(address);
    expect((await placeholderAddress("9".repeat(20), "a key")).indexOf("@")).toBeLessThanOrEqual(64);
  });

  it("R9324004 names nobody when Roblox refuses, fails or answers no player", async () => {
    const warned = vi.spyOn(console, "warn").mockImplementation(() => undefined);
    for (const [answer, status] of [
      [() => new Response(null, { status: 401 }), 401],
      [() => new Response(null, { status: 500 }), 502],
      [() => new Response("not json"), 502],
      [() => Promise.reject(new Error("timed out")), 502],
      [() => Response.json({ name: "nobody" }), 502],
      [() => Response.json({ ...PLAYER, sub: "1@x.test" }), 502],
    ] as const) {
      roblox(answer);
      expect((await ask()).status).toBe(status);
    }
    expect(JSON.stringify(warned.mock.calls)).not.toMatch(/roblox-token|Builderman/u);
  });

  it("R9324004 asks Roblox nothing without a token, or for another method", async () => {
    const fetched = roblox(() => Response.json(PLAYER));
    expect((await ask({})).status).toBe(401);
    expect((await ask({ headers: { Authorization: "Basic eA==" } })).status).toBe(401);
    expect((await ask({ method: "POST" })).status).toBe(405);
    expect(fetched).not.toHaveBeenCalled();
  });

  it("R9324004 is there only for a site on Amplify, and is no route of the server's", () => {
    expect(answersRobloxProfile(ENV)).toBe(true);
    expect(answersRobloxProfile({ ...ENV, AMPLIFY_BACKEND_URL: "" })).toBe(false);
    expect(answersRobloxProfile({ AMPLIFY_BACKEND_URL: ENV.AMPLIFY_BACKEND_URL })).toBe(false);
    expect(SERVER_ROUTE_TABLE.some(([, path]) => path === ROBLOX_PROFILE_PATH)).toBe(false);
  });

  it("limits one address to its allowance, then answers 429 with Retry-After", async () => {
    const fetched = roblox(() => Response.json(PLAYER));
    const address = "203.0.113.21";
    for (let n = 0; n < ROBLOX_PROFILE_REQUESTS_PER_ADDRESS; n += 1) {
      expect((await ask({ headers: { Authorization: TOKEN } }, address)).status).toBe(200);
      // Every allowed call reaches Roblox: nothing is served from a cache.
      expect(fetched).toHaveBeenCalledTimes(n + 1);
    }
    const limited = await ask({ headers: { Authorization: TOKEN } }, address);
    expect(limited.status).toBe(429);
    expect(fetched).toHaveBeenCalledTimes(ROBLOX_PROFILE_REQUESTS_PER_ADDRESS);
    expect(await limited.json()).toEqual({ error: "rate_limited" });
    const retryAfter = Number(limited.headers.get("Retry-After"));
    expect(Number.isInteger(retryAfter)).toBe(true);
    expect(retryAfter).toBeGreaterThan(0);
    expect(retryAfter).toBeLessThanOrEqual(ROBLOX_PROFILE_WINDOW_MS / 1000);
    expect(limited.headers.get("Cache-Control")).toBe("no-store");
    for (const [name, value] of Object.entries(SECURITY_HEADERS)) {
      expect(limited.headers.get(name)).toBe(value);
    }
  });

  it("resets the allowance after the window", async () => {
    vi.useFakeTimers();
    try {
      const fetched = roblox(() => Response.json(PLAYER));
      const address = "203.0.113.22";
      for (let n = 0; n < ROBLOX_PROFILE_REQUESTS_PER_ADDRESS; n += 1) {
        expect((await ask({ headers: { Authorization: TOKEN } }, address)).status).toBe(200);
      }
      expect((await ask({ headers: { Authorization: TOKEN } }, address)).status).toBe(429);
      await vi.advanceTimersByTimeAsync(ROBLOX_PROFILE_WINDOW_MS + 1000);
      expect((await ask({ headers: { Authorization: TOKEN } }, address)).status).toBe(200);
      expect(fetched).toHaveBeenCalledTimes(ROBLOX_PROFILE_REQUESTS_PER_ADDRESS + 1);
    } finally {
      vi.useRealTimers();
    }
  });

  it("holds a separate allowance per address", async () => {
    const fetched = roblox(() => Response.json(PLAYER));
    for (let n = 0; n < ROBLOX_PROFILE_REQUESTS_PER_ADDRESS; n += 1) {
      expect((await ask({ headers: { Authorization: TOKEN } }, "203.0.113.23")).status).toBe(200);
    }
    expect((await ask({ headers: { Authorization: TOKEN } }, "203.0.113.23")).status).toBe(429);
    expect((await ask({ headers: { Authorization: TOKEN } }, "203.0.113.24")).status).toBe(200);
    expect(fetched).toHaveBeenCalledTimes(ROBLOX_PROFILE_REQUESTS_PER_ADDRESS + 1);
  });

  it("spends nothing on refusals and never serves a cached profile", async () => {
    const fetched = vi.fn(async (_url: string, init: RequestInit) => {
      const authorization = (init.headers as Record<string, string>).Authorization ?? "";
      return Response.json({ ...PLAYER, sub: authorization.endsWith("one") ? "101" : "202" });
    });
    vi.stubGlobal("fetch", fetched);
    const address = "203.0.113.25";
    expect((await ask({}, address)).status).toBe(401);
    expect((await ask({ headers: { Authorization: "Basic eA==" } }, address)).status).toBe(401);
    expect((await ask({ method: "POST" }, address)).status).toBe(405);
    expect(fetched).not.toHaveBeenCalled();
    for (let n = 0; n < ROBLOX_PROFILE_REQUESTS_PER_ADDRESS; n += 1) {
      const token = n % 2 === 0 ? "Bearer token-one" : "Bearer token-two";
      const answered = await ask({ headers: { Authorization: token } }, address);
      expect(answered.status).toBe(200);
      // Each caller gets their own player back, not another caller's answer.
      expect(((await answered.json()) as { sub: string }).sub).toBe(n % 2 === 0 ? "101" : "202");
    }
    expect(fetched).toHaveBeenCalledTimes(ROBLOX_PROFILE_REQUESTS_PER_ADDRESS);
  });

  it("counts a caller with no address against one shared allowance", async () => {
    const fetched = roblox(() => Response.json(PLAYER));
    const bare = (): Promise<Response> =>
      robloxProfile(
        new Request(`https://jackioh.example.test${ROBLOX_PROFILE_PATH}`, {
          headers: { Authorization: TOKEN },
        }),
        ENV,
      );
    for (let n = 0; n < ROBLOX_PROFILE_REQUESTS_PER_ADDRESS; n += 1) {
      expect((await bare()).status).toBe(200);
    }
    expect((await bare()).status).toBe(429);
    expect(fetched).toHaveBeenCalledTimes(ROBLOX_PROFILE_REQUESTS_PER_ADDRESS);
  });
});
