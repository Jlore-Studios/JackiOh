import { afterEach, describe, expect, it, vi } from "vitest";

import { AUTH_PLACEHOLDER_EMAIL_DOMAIN } from "../../web/src/wire/serverConfig.ts";
import {
  ROBLOX_PROFILE_PATH,
  ROBLOX_USERINFO_URL,
  answersRobloxProfile,
  placeholderAddress,
  robloxProfile,
} from "./roblox.ts";
import { SERVER_ROUTE_TABLE } from "./serverRoutes.ts";

const ENV = { AMPLIFY_BACKEND_URL: "https://backend.example.test", ENGINE_SECRET_KEY: "a key" };
const PLAYER = { sub: "12345", name: "Display", preferred_username: "Builderman", picture: "https://x.test/p.png" };

const ask = (init: RequestInit = { headers: { Authorization: "Bearer roblox-token" } }): Promise<Response> =>
  robloxProfile(new Request(`https://jackioh.example.test${ROBLOX_PROFILE_PATH}`, init), ENV);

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
});
