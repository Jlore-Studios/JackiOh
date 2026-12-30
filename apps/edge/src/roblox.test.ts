import { afterEach, describe, expect, it, vi } from "vitest";

import { AUTH_PLACEHOLDER_EMAIL_DOMAIN } from "../../web/src/wire/serverConfig.ts";
import {
  ROBLOX_PROFILE_CALLS_PER_TOKEN,
  ROBLOX_PROFILE_PATH,
  ROBLOX_PROFILE_REFUSALS_PER_ADDRESS,
  ROBLOX_PROFILE_WINDOW_MS,
  ROBLOX_TIMEOUT_MS,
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
// The allowances outlive a test, so each test of them below takes addresses and tokens no other test uses.
const ask = (
  init: RequestInit = { headers: { Authorization: TOKEN } },
  address = "198.51.100.7",
): Promise<Response> => {
  const headers = new Headers(init.headers);
  headers.set("CF-Connecting-IP", address);
  return robloxProfile(new Request(`https://jackioh.example.test${ROBLOX_PROFILE_PATH}`, { ...init, headers }), ENV);
};

const askWith = (token: string, address: string): Promise<Response> =>
  ask({ headers: { Authorization: `Bearer ${token}` } }, address);

/** Roblox as it is: a `good-<id>` token is that player's, and any other is refused. */
function robloxKnowing() {
  const fetched = vi.fn(async (_url: string, init: RequestInit) => {
    const id = /^Bearer good-(\d+)$/iu.exec(new Headers(init.headers).get("Authorization") ?? "")?.[1];
    return id === undefined ? new Response(null, { status: 401 }) : Response.json({ ...PLAYER, sub: id });
  });
  vi.stubGlobal("fetch", fetched);
  return fetched;
}

async function expectLimited(limited: Response): Promise<void> {
  expect(limited.status).toBe(429);
  expect(await limited.json()).toEqual({ error: "rate_limited" });
  const retryAfter = Number(limited.headers.get("Retry-After"));
  expect(Number.isInteger(retryAfter)).toBe(true);
  expect(retryAfter).toBeGreaterThan(0);
  expect(retryAfter).toBeLessThanOrEqual(ROBLOX_PROFILE_WINDOW_MS / 1000);
  expect(limited.headers.get("Cache-Control")).toBe("no-store");
  for (const [name, value] of Object.entries(SECURITY_HEADERS)) expect(limited.headers.get(name)).toBe(value);
}

function roblox(answer: () => Response | Promise<Response>) {
  const fetched = vi.fn<(url: string, init: RequestInit) => Promise<Response>>(async () => answer());
  vi.stubGlobal("fetch", fetched);
  return fetched;
}

afterEach(() => {
  vi.useRealTimers();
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
    // The server reads the id back out of this one (`auth::amplify::roblox_id_of`).
    expect(address).toBe(`12345.918ae45de9effd0bd82bb6ab33f19bf9@${AUTH_PLACEHOLDER_EMAIL_DOMAIN}`);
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

  it("never limits Amplify's address, which signs in many players, and answers each their own profile", async () => {
    const fetched = robloxKnowing();
    const players = 5 * Math.max(ROBLOX_PROFILE_REFUSALS_PER_ADDRESS, ROBLOX_PROFILE_CALLS_PER_TOKEN);
    for (let n = 1; n <= players; n += 1) {
      const answered = await askWith(`good-${n}`, "203.0.113.20");
      expect(answered.status).toBe(200);
      expect(await answered.json()).toMatchObject({ id: `${n}` });
      expect(fetched).toHaveBeenCalledTimes(n);
    }
  });

  it("limits an address whose tokens Roblox refuses, then answers 429 with Retry-After", async () => {
    const fetched = robloxKnowing();
    for (let n = 0; n < ROBLOX_PROFILE_REFUSALS_PER_ADDRESS; n += 1) {
      expect((await askWith(`junk-a${n}`, "203.0.113.21")).status).toBe(401);
    }
    await expectLimited(await askWith("junk-a-last", "203.0.113.21"));
    expect(fetched).toHaveBeenCalledTimes(ROBLOX_PROFILE_REFUSALS_PER_ADDRESS);
    // Another address still has its own allowance.
    expect((await askWith("junk-a-last", "203.0.113.22")).status).toBe(401);
    expect(fetched).toHaveBeenCalledTimes(ROBLOX_PROFILE_REFUSALS_PER_ADDRESS + 1);
  });

  it("asks Roblox no more than the allowance for tokens sent all at once", async () => {
    // Slow enough that every call of the burst is in before Roblox answers the first.
    const fetched = roblox(async () => {
      await new Promise((resolve) => setTimeout(resolve, 100));
      return new Response(null, { status: 401 });
    });
    const burst = Array.from({ length: 5 * ROBLOX_PROFILE_REFUSALS_PER_ADDRESS }, (_, n) =>
      askWith(`junk-f${n}`, "203.0.113.29"),
    );
    const answers = await Promise.all(burst);
    expect(fetched).toHaveBeenCalledTimes(ROBLOX_PROFILE_REFUSALS_PER_ADDRESS);
    expect(answers.filter(({ status }) => status === 401)).toHaveLength(ROBLOX_PROFILE_REFUSALS_PER_ADDRESS);
    for (const limited of answers.filter(({ status }) => status !== 401)) await expectLimited(limited);
    // The refusals count on once the burst is over.
    await expectLimited(await askWith("junk-f-last", "203.0.113.29"));
    expect(fetched).toHaveBeenCalledTimes(ROBLOX_PROFILE_REFUSALS_PER_ADDRESS);
  });

  it("holds a place for each call in flight beside the refusals, and gives it back once Roblox answers", async () => {
    vi.spyOn(console, "warn").mockImplementation(() => undefined);
    const address = "203.0.113.30";
    robloxKnowing();
    expect((await askWith("junk-g", address)).status).toBe(401);
    const settle: ((answer: Response | Error) => void)[] = [];
    const fetched = roblox(
      () =>
        new Promise((resolve, reject) => {
          settle.push((answer) => {
            if (answer instanceof Error) reject(answer);
            else resolve(answer);
          });
        }),
    );
    const places = ROBLOX_PROFILE_REFUSALS_PER_ADDRESS - 1;
    const asking = Array.from({ length: places }, (_, n) => askWith(`good-90${n}`, address));
    await vi.waitFor(() => {
      expect(fetched).toHaveBeenCalledTimes(places);
    });
    const limited = await askWith("good-9100", address);
    expect(limited.headers.get("Retry-After")).toBe(`${ROBLOX_TIMEOUT_MS / 1000}`);
    await expectLimited(limited);
    // A profile, an error and a timeout each give their place back.
    settle.forEach((answerWith, n) => {
      answerWith([Response.json(PLAYER), new Response(null, { status: 500 }), new Error("timed out")][n % 3] ?? new Error("none"));
    });
    await Promise.all(asking);
    robloxKnowing();
    const next = await Promise.all(Array.from({ length: places }, (_, n) => askWith(`good-92${n}`, address)));
    expect(next.map(({ status }) => status)).toEqual(Array<number>(places).fill(200));
  });

  it("R190: counts an IPv6 address by its /56, however it is written, and another /56 apart", async () => {
    const fetched = robloxKnowing();
    for (let n = 0; n < ROBLOX_PROFILE_REFUSALS_PER_ADDRESS; n += 1) {
      // A new /64 of the one /56 each time.
      expect((await askWith(`junk-d${n}`, `2001:db8:1:${(0x200 + n).toString(16)}::${n + 1}`)).status).toBe(401);
    }
    for (const same of ["2001:db8:1:2ff:ffff:ffff:ffff:ffff", "2001:0DB8:0001:0200:0:0:0:0"]) {
      await expectLimited(await askWith("junk-d-last", same));
    }
    expect(fetched).toHaveBeenCalledTimes(ROBLOX_PROFILE_REFUSALS_PER_ADDRESS);
    for (const other of ["2001:db8:1:300::1", "2001:db8:1:1ff::1", "2001:db8:2:200::1"]) {
      expect((await askWith(`junk-d-${other}`, other)).status).toBe(401);
    }
  });

  it("R190: counts an IPv4-mapped IPv6 address as its IPv4 address, and an IPv4 address whole", async () => {
    robloxKnowing();
    for (let n = 0; n < ROBLOX_PROFILE_REFUSALS_PER_ADDRESS; n += 1) {
      expect((await askWith(`junk-e${n}`, n % 2 === 0 ? "::ffff:203.0.113.27" : "::ffff:cb00:711b")).status).toBe(401);
    }
    await expectLimited(await askWith("junk-e-last", "203.0.113.27"));
    expect((await askWith("junk-e-last", "::ffff:203.0.113.28")).status).toBe(401);
  });

  it("limits one token whatever address or scheme case it comes with, and caches no answer", async () => {
    const fetched = robloxKnowing();
    for (let n = 0; n < ROBLOX_PROFILE_CALLS_PER_TOKEN; n += 1) {
      expect((await askWith("good-7001", `203.0.113.${100 + n}`)).status).toBe(200);
      expect(fetched).toHaveBeenCalledTimes(n + 1);
    }
    await expectLimited(await askWith("good-7001", "203.0.113.23"));
    await expectLimited(await ask({ headers: { Authorization: "bearer good-7001" } }, "203.0.113.23"));
    expect(fetched).toHaveBeenCalledTimes(ROBLOX_PROFILE_CALLS_PER_TOKEN);
    expect((await askWith("good-7002", "203.0.113.23")).status).toBe(200);
  });

  it("resets both allowances once the wait it named is over", async () => {
    vi.useFakeTimers();
    robloxKnowing();
    for (let n = 0; n < ROBLOX_PROFILE_REFUSALS_PER_ADDRESS; n += 1) await askWith(`junk-b${n}`, "203.0.113.24");
    for (let n = 0; n < ROBLOX_PROFILE_CALLS_PER_TOKEN; n += 1) await askWith("good-7003", "203.0.113.25");
    vi.advanceTimersByTime(1500);
    const limited = [await askWith("good-7004", "203.0.113.24"), await askWith("good-7003", "203.0.113.25")];
    for (const refusal of limited) {
      expect(refusal.status).toBe(429);
      expect(refusal.headers.get("Retry-After")).toBe(`${Math.ceil((ROBLOX_PROFILE_WINDOW_MS - 1500) / 1000)}`);
    }
    vi.advanceTimersByTime(ROBLOX_PROFILE_WINDOW_MS - 1501);
    expect((await askWith("good-7004", "203.0.113.24")).status).toBe(429);
    expect((await askWith("good-7003", "203.0.113.25")).status).toBe(429);
    vi.advanceTimersByTime(1);
    expect((await askWith("good-7004", "203.0.113.24")).status).toBe(200);
    expect((await askWith("good-7003", "203.0.113.25")).status).toBe(200);
  });

  it("spends an address's allowance neither on the route's own refusals nor on Roblox failing", async () => {
    vi.spyOn(console, "warn").mockImplementation(() => undefined);
    const address = "203.0.113.26";
    roblox(() => new Response(null, { status: 500 }));
    for (let n = 0; n <= ROBLOX_PROFILE_REFUSALS_PER_ADDRESS; n += 1) {
      expect((await ask({}, address)).status).toBe(401);
      expect((await ask({ method: "POST" }, address)).status).toBe(405);
      expect((await askWith(`good-80${n}`, address)).status).toBe(502);
    }
    robloxKnowing();
    expect((await askWith("good-8100", address)).status).toBe(200);
  });

  it("counts callers with no address against one shared allowance", async () => {
    const fetched = robloxKnowing();
    const bare = (token: string): Promise<Response> =>
      robloxProfile(
        new Request(`https://jackioh.example.test${ROBLOX_PROFILE_PATH}`, {
          headers: { Authorization: `Bearer ${token}` },
        }),
        ENV,
      );
    for (let n = 0; n < ROBLOX_PROFILE_REFUSALS_PER_ADDRESS; n += 1) {
      expect((await bare(`junk-c${n}`)).status).toBe(401);
    }
    await expectLimited(await bare("junk-c-last"));
    expect(fetched).toHaveBeenCalledTimes(ROBLOX_PROFILE_REFUSALS_PER_ADDRESS);
  });
});
