// @vitest-environment node
// Only the dashboard's routes are forwarded; every other `/api/*` path is a 404. #6022: the awake route only
// with an Access token.

import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";

import {
  ACCESS_CERTS_TTL_SECONDS,
  ACCESS_CERTS_URL,
  ACCESS_TEAM,
  ACCESS_TOKEN_HEADER,
  accessVerified,
  forgetAccessCerts,
} from "./access.ts";
import { UPSTREAM_TIMEOUT_MS } from "./headers.ts";
import worker, { SECURITY_HEADERS, forwards, notFound, refused, type Env } from "./index.ts";
import { AWAKE_PATH, PIPELINE_PATH, TRAFFIC_PATH } from "./routes.ts";

const ORIGIN = "https://admin.jackioh.com";

const ALLOWED: [string, string][] = [
  ["GET", "/api/auth/me"],
  ["GET", "/api/admin/me"],
  ["GET", "/api/admin/rating"],
  ["PUT", "/api/admin/rating"],
  ["POST", "/api/admin/rating/reset"],
  ["GET", "/api/admin/leaderboard"],
  ["GET", "/api/admin/news"],
  ["POST", "/api/admin/news"],
  ["DELETE", "/api/admin/news/post-1"],
  ["GET", "/api/admin/audit"],
  ["GET", "/api/admin/live"],
  ["GET", "/api/admin/matches/m-1"],
  ["GET", "/api/admin/replays/m-1"],
  ["POST", "/api/dev/xp"],
  ["POST", "/api/dev/jlore"],
  ["POST", "/api/dev/fill"],
  ["POST", "/api/dev/cosmetics"],
  ["POST", "/api/dev/clear/everything"],
  ["POST", "/api/dev/bar/card"],
  ["POST", "/api/dev/quests"],
  ["POST", "/api/dev/quests/q-1/complete"],
  ["GET", "/api/quests"],
  ["GET", "/api/wallet"],
];

const REFUSED: [string, string][] = [
  // Another method on a GET-only route.
  ["POST", "/api/auth/me"],
  ["DELETE", "/api/quests"],
  ["POST", "/api/wallet"],
  // The rest of the server's surface.
  ["GET", "/api/profile"],
  ["DELETE", "/api/account"],
  ["POST", "/api/auth/signin"],
  ["GET", "/api/auth/me/extra"],
  ["POST", "/api/quests/q-1/replace"],
  ["GET", "/api/leaderboard"],
  ["GET", "/api/news"],
  ["GET", "/api/catalog"],
  ["GET", "/api/"],
  ["GET", "/api"],
  // A prefix without its slash, or one only inside the path.
  ["GET", "/api/admin"],
  ["GET", "/api/adminx/me"],
  ["POST", "/api/devx"],
  ["GET", "/x/api/admin/me"],
  // Not the server's at all: static files never reach the Worker, and the probes are the site's.
  ["GET", "/"],
  ["GET", "/healthz"],
  ["GET", "/readyz"],
  ["GET", "/ws/match"],
];

describe("forwards", () => {
  it.each(ALLOWED)("hands on %s %s", (method, path) => {
    expect(forwards(method, path)).toBe(true);
  });

  it.each(REFUSED)("refuses %s %s", (method, path) => {
    expect(forwards(method, path)).toBe(false);
  });
});

function harness(): { env: Env; site: ReturnType<typeof vi.fn> } {
  const site = vi.fn((_request: Request) => Promise.resolve(new Response("from the site", { status: 200 })));
  return { env: { SITE: { fetch: site } as unknown as Fetcher }, site };
}

/** The runtime's own carries `cf`, which a test has no use for. */
const incoming = (path: string, init: RequestInit): Parameters<typeof worker.fetch>[0] =>
  new Request(`${ORIGIN}${path}`, init) as Parameters<typeof worker.fetch>[0];

/** #8665: the runtime's execution context, which only the traffic route uses. */
const ctx = { waitUntil: (_work: Promise<unknown>): void => undefined, passThroughOnException: (): void => undefined } as unknown as ExecutionContext;

const call = (env: Env, method: string, path: string): Promise<Response> => worker.fetch(incoming(path, { method }), env, ctx);

describe("the Worker's fetch", () => {
  it("hands an allowed request to the site's Worker as it came: method, path, query, headers and body", async () => {
    const { env, site } = harness();
    const request = incoming("/api/admin/leaderboard?ladder=random", {
      method: "GET",
      headers: { authorization: "Bearer token-1" },
    });
    const answer = await worker.fetch(request, env, ctx);
    expect(await answer.text()).toBe("from the site");
    expect(site).toHaveBeenCalledTimes(1);
    expect(site.mock.calls[0]?.[0]).toBe(request);
  });

  it.each(REFUSED.filter(([, path]) => path.startsWith("/api")))(
    "answers %s %s 404 in the server's error shape and never forwards it",
    async (method, path) => {
      const { env, site } = harness();
      const answer = await call(env, method, path);
      expect(answer.status).toBe(404);
      const body = (await answer.json()) as { error: { code: string; message: string } };
      expect(body.error.code).toBe("not_found");
      expect(body.error.message.length).toBeGreaterThan(0);
      expect(site).not.toHaveBeenCalled();
    },
  );

  it("never forwards a path that only reaches an allowed prefix through dot segments", async () => {
    const { env, site } = harness();
    for (const path of ["/api/admin/../account", "/api/admin/%2e%2e/account", "/api/dev/./../../profile"]) {
      const answer = await call(env, "DELETE", path);
      expect(answer.status, path).toBe(404);
    }
    expect(site).not.toHaveBeenCalled();
  });

  it("hands a forwarded answer on untouched: no security header added", async () => {
    const { env, site } = harness();
    const answer = await call(env, "GET", "/api/admin/me");
    expect(site).toHaveBeenCalledTimes(1);
    expect(answer.headers.get("X-Content-Type-Options")).toBeNull();
  });
});

describe("#6028 the pipeline route is the Worker's own", () => {
  it.each(["GET", "POST", "PUT", "DELETE"])("never forwards %s to the site's Worker, whatever Access says", async (method) => {
    const { env, site } = harness();
    expect(forwards(method, PIPELINE_PATH)).toBe(false);
    const answer = await call(env, method, PIPELINE_PATH);
    expect(answer.status).toBe(method === "GET" ? 403 : 405);
    expect(site).not.toHaveBeenCalled();
  });
});

describe("#7616 awake and traffic answer a wrong method 405 themselves", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  describe.each([
    ["awake", AWAKE_PATH],
    ["traffic", TRAFFIC_PATH],
  ])("%s", (_name, path) => {
    it.each(["GET", "POST", "PUT", "DELETE"])("forwards is false for %s", (method) => {
      expect(forwards(method, path)).toBe(false);
    });

    it.each(["POST", "PUT", "DELETE", "HEAD", "OPTIONS"])(
      "answers %s 405 with Allow: GET, never calling the site or Access's keys",
      async (method) => {
        const certsFetch = vi.fn(() => Promise.resolve(new Response(null, { status: 500 })));
        vi.stubGlobal("fetch", certsFetch);
        const { env, site } = harness();
        const answer = await call({ ...env, ACCESS_AUD: "aud" }, method, path);
        expect(answer.status).toBe(405);
        expect(answer.headers.get("Allow")).toBe("GET");
        expect(answer.headers.get("X-Frame-Options")).toBe("DENY");
        const body = (await answer.json()) as { error: { code: string; message: string } };
        expect(body.error.code).toBe("method_not_allowed");
        expect(site).not.toHaveBeenCalled();
        expect(certsFetch).not.toHaveBeenCalled();
      },
    );

    it("still refuses a GET with no token 403 and never calls the site", async () => {
      const { env, site } = harness();
      const answer = await call(env, "GET", path);
      expect(answer.status).toBe(403);
      expect(site).not.toHaveBeenCalled();
    });
  });
});

describe("#4297 the dashboard Worker's own 404", () => {
  it("keeps the server's error shape and status", async () => {
    const answer = notFound();
    expect(answer.status).toBe(404);
    const body = (await answer.json()) as { error: { code: string; message: string } };
    expect(body.error.code).toBe("not_found");
    expect(body.error.message.length).toBeGreaterThan(0);
  });

  it("carries exactly the four static headers, no CSP and no Permissions-Policy", async () => {
    expect(Object.keys(SECURITY_HEADERS).sort()).toEqual([
      "Referrer-Policy",
      "Strict-Transport-Security",
      "X-Content-Type-Options",
      "X-Frame-Options",
    ]);
    const answer = notFound();
    expect(answer.headers.get("X-Content-Type-Options")).toBe("nosniff");
    expect(answer.headers.get("X-Frame-Options")).toBe("DENY");
    expect(answer.headers.get("Referrer-Policy")).toBe("strict-origin-when-cross-origin");
    expect(answer.headers.get("Strict-Transport-Security")).toBe("max-age=31536000; includeSubDomains");
  });
});

describe("#6022 the awake route needs Cloudflare Access's token", () => {
  const AUD = "aud-tag-of-the-dashboard";
  const KID = "key-1";
  const ROTATED_KID = "key-2";
  const NOW_S = 1_800_000_000;
  const RS256 = { name: "RSASSA-PKCS1-v1_5", hash: "SHA-256" } as const;
  let signer: CryptoKeyPair;
  let stranger: CryptoKeyPair;
  let rotated: CryptoKeyPair;
  let rotatedJwk: JsonWebKey;
  let certs: { keys: JsonWebKey[] };

  const generate = async (): Promise<CryptoKeyPair> =>
    (await crypto.subtle.generateKey(
      { ...RS256, modulusLength: 2048, publicExponent: new Uint8Array([1, 0, 1]) },
      true,
      ["sign", "verify"],
    )) as CryptoKeyPair;

  beforeAll(async () => {
    signer = await generate();
    stranger = await generate();
    rotated = await generate();
    const jwk = (await crypto.subtle.exportKey("jwk", signer.publicKey)) as JsonWebKey;
    certs = { keys: [{ ...jwk, kid: KID } as JsonWebKey] };
    rotatedJwk = (await crypto.subtle.exportKey("jwk", rotated.publicKey)) as JsonWebKey;
  });

  afterEach(() => {
    forgetAccessCerts();
    vi.unstubAllGlobals();
    vi.useRealTimers();
  });

  const base64url = (bytes: Uint8Array): string =>
    btoa(String.fromCharCode(...bytes))
      .replace(/\+/gu, "-")
      .replace(/\//gu, "_")
      .replace(/=/gu, "");
  const part = (value: unknown): string => base64url(new TextEncoder().encode(JSON.stringify(value)));

  async function token(
    claims: Record<string, unknown> = {},
    options: { key?: CryptoKey; header?: Record<string, unknown> } = {},
  ): Promise<string> {
    const head = part({ alg: "RS256", kid: KID, typ: "JWT", ...options.header });
    const body = part({ iss: ACCESS_TEAM, aud: [AUD], exp: NOW_S + 60, nbf: NOW_S - 60, ...claims });
    const signature = await crypto.subtle.sign(RS256, options.key ?? signer.privateKey, new TextEncoder().encode(`${head}.${body}`));
    return `${head}.${body}.${base64url(new Uint8Array(signature))}`;
  }

  /** The team's keys from `fetch`, and the clock at `NOW_S`. */
  function accessUp(): ReturnType<typeof vi.fn> {
    vi.useFakeTimers({ now: NOW_S * 1000, toFake: ["Date"] });
    const fetch = vi.fn((url: string) =>
      Promise.resolve(url === ACCESS_CERTS_URL ? Response.json(certs) : new Response(null, { status: 404 })),
    );
    vi.stubGlobal("fetch", fetch);
    return fetch;
  }

  const awake = (env: Env, headers: Record<string, string> = {}): Promise<Response> =>
    worker.fetch(incoming(AWAKE_PATH, { method: "GET", headers }), env, ctx);

  it("forwards a request carrying a token Access signed for this application", async () => {
    const certsFetch = accessUp();
    const { env, site } = harness();

    const answer = await awake({ ...env, ACCESS_AUD: AUD }, { [ACCESS_TOKEN_HEADER]: await token() });

    expect(await answer.text()).toBe("from the site");
    expect(site).toHaveBeenCalledTimes(1);
    expect(certsFetch).toHaveBeenCalledWith(ACCESS_CERTS_URL, { signal: expect.any(AbortSignal) });
  });

  it("refuses a request with no token 403, before any forward", async () => {
    accessUp();
    const { env, site } = harness();

    const answer = await awake({ ...env, ACCESS_AUD: AUD });

    expect(answer.status).toBe(403);
    const body = (await answer.json()) as { error: { code: string; message: string } };
    expect(body.error.code).toBe("forbidden");
    expect(answer.headers.get("X-Frame-Options")).toBe("DENY");
    expect(site).not.toHaveBeenCalled();
  });

  it("refuses every token that is not a valid one, before any forward", async () => {
    accessUp();
    const { env, site } = harness();
    const bad: [string, string][] = [
      ["another key's signature", await token({}, { key: stranger.privateKey })],
      ["another application's audience", await token({ aud: ["someone-else"] })],
      ["another issuer", await token({ iss: "https://evil.cloudflareaccess.com" })],
      ["expired", await token({ exp: NOW_S - 1 })],
      ["no expiry", await token({ exp: undefined })],
      ["not yet valid", await token({ nbf: NOW_S + 60 })],
      ["an unknown key id", await token({}, { header: { kid: "key-2" } })],
      ["no algorithm but none", unsigned(await token({}, { header: { alg: "none" } }))],
      ["a body changed after signing", await tampered()],
      ["not a token", "not-a-token"],
    ];
    for (const [label, value] of bad) {
      const answer = await awake({ ...env, ACCESS_AUD: AUD }, { [ACCESS_TOKEN_HEADER]: value });
      expect(answer.status, label).toBe(403);
    }
    expect(site).not.toHaveBeenCalled();

    function unsigned(value: string): string {
      return `${value.slice(0, value.lastIndexOf("."))}.`;
    }

    async function tampered(): Promise<string> {
      const [head, , signature] = (await token()).split(".");
      return `${head ?? ""}.${part({ iss: ACCESS_TEAM, aud: [AUD], exp: NOW_S + 999_999 })}.${signature ?? ""}`;
    }
  });

  it("accepts the audience as a single string too", async () => {
    accessUp();
    expect(await accessVerified(await token({ aud: AUD }), AUD, NOW_S * 1000, () => Promise.resolve(certs))).toBe(true);
  });

  it("refuses when ACCESS_AUD is not set, saying so, before any forward", async () => {
    accessUp();
    const { env, site } = harness();

    const answer = await awake(env, { [ACCESS_TOKEN_HEADER]: await token() });

    expect(answer.status).toBe(403);
    const body = (await answer.json()) as { error: { message: string } };
    expect(body.error.message).toBe(((await refused(false).json()) as { error: { message: string } }).error.message);
    expect(body.error.message).toContain("ACCESS_AUD");
    expect(site).not.toHaveBeenCalled();
  });

  it("refuses when Access's keys cannot be read, before any forward", async () => {
    vi.useFakeTimers({ now: NOW_S * 1000, toFake: ["Date"] });
    vi.stubGlobal("fetch", vi.fn(() => Promise.resolve(new Response("down", { status: 503 }))));
    const { env, site } = harness();

    const answer = await awake({ ...env, ACCESS_AUD: AUD }, { [ACCESS_TOKEN_HEADER]: await token() });

    expect(answer.status).toBe(403);
    expect(site).not.toHaveBeenCalled();
  });

  it("#7697 bounds the certs download with the shared timeout, and refuses an abort as 403", async () => {
    vi.useFakeTimers({ now: NOW_S * 1000, toFake: ["Date"] });
    const certsFetch = vi.fn((url: string) =>
      url === ACCESS_CERTS_URL
        ? Promise.reject(new DOMException("The operation was aborted.", "TimeoutError"))
        : Promise.resolve(new Response(null, { status: 404 })),
    );
    vi.stubGlobal("fetch", certsFetch);
    const timeout = vi.spyOn(AbortSignal, "timeout");
    try {
      const { env, site } = harness();

      const answer = await awake({ ...env, ACCESS_AUD: AUD }, { [ACCESS_TOKEN_HEADER]: await token() });

      expect(answer.status).toBe(403);
      expect(site).not.toHaveBeenCalled();
      expect(timeout).toHaveBeenCalledWith(UPSTREAM_TIMEOUT_MS);
      expect(UPSTREAM_TIMEOUT_MS).toBe(10_000);
      expect(certsFetch).toHaveBeenCalledWith(ACCESS_CERTS_URL, { signal: expect.any(AbortSignal) });
    } finally {
      timeout.mockRestore();
    }
  });

  it("asks nothing of the rest of the dashboard's routes, which the server checks itself", async () => {
    const fetch = vi.fn();
    vi.stubGlobal("fetch", fetch);
    const { env, site } = harness();

    await call(env, "GET", "/api/admin/me");

    expect(site).toHaveBeenCalledTimes(1);
    expect(fetch).not.toHaveBeenCalled();
  });

  describe("#6691 the keys are held a few minutes", () => {
    const certCalls = (fetch: ReturnType<typeof vi.fn>): number =>
      fetch.mock.calls.filter((call) => call[0] === ACCESS_CERTS_URL).length;

    it("serves several checks in the TTL from one fetch of the keys", async () => {
      const certsFetch = accessUp();
      const { env, site } = harness();

      for (const value of [await token(), await token({ aud: AUD })]) {
        const answer = await awake({ ...env, ACCESS_AUD: AUD }, { [ACCESS_TOKEN_HEADER]: value });
        expect(answer.status).toBe(200);
      }

      expect(site).toHaveBeenCalledTimes(2);
      expect(certCalls(certsFetch)).toBe(1);
    });

    it("refetches once on an unknown key id and passes when the new set holds it", async () => {
      const certsFetch = accessUp();
      const { env, site } = harness();
      const afterRotation = await token({}, { key: rotated.privateKey, header: { kid: ROTATED_KID } });
      const rotatedCerts = { keys: [{ ...rotatedJwk, kid: ROTATED_KID } as JsonWebKey] };
      let downloads = 0;
      certsFetch.mockImplementation((url: string) => {
        downloads += 1;
        const serving = url === ACCESS_CERTS_URL && downloads > 1 ? rotatedCerts : certs;
        return Promise.resolve(
          url === ACCESS_CERTS_URL ? Response.json(serving) : new Response(null, { status: 404 }),
        );
      });

      const answer = await awake({ ...env, ACCESS_AUD: AUD }, { [ACCESS_TOKEN_HEADER]: afterRotation });

      expect(answer.status).toBe(200);
      expect(site).toHaveBeenCalledTimes(1);
      expect(downloads).toBe(2);
      expect(certCalls(certsFetch)).toBe(2);
    });

    it("refuses an unknown key id the refetch still does not hold, after one refetch", async () => {
      const certsFetch = accessUp();
      const { env, site } = harness();
      const unknown = await token({}, { key: rotated.privateKey, header: { kid: ROTATED_KID } });

      const answer = await awake({ ...env, ACCESS_AUD: AUD }, { [ACCESS_TOKEN_HEADER]: unknown });

      expect(answer.status).toBe(403);
      expect(site).not.toHaveBeenCalled();
      expect(certCalls(certsFetch)).toBe(2);
    });

    it("refetches an entry past its TTL", async () => {
      const certsFetch = accessUp();
      const { env, site } = harness();

      const first = await awake({ ...env, ACCESS_AUD: AUD }, { [ACCESS_TOKEN_HEADER]: await token() });
      expect(first.status).toBe(200);

      vi.setSystemTime(NOW_S * 1000 + (ACCESS_CERTS_TTL_SECONDS + 1) * 1000);
      const later = await token({ exp: NOW_S + ACCESS_CERTS_TTL_SECONDS + 120 });
      const second = await awake({ ...env, ACCESS_AUD: AUD }, { [ACCESS_TOKEN_HEADER]: later });

      expect(second.status).toBe(200);
      expect(site).toHaveBeenCalledTimes(2);
      expect(certCalls(certsFetch)).toBe(2);
    });

    it("verifies against the warm entry when the refetch fails", async () => {
      const certsFetch = accessUp();
      const { env, site } = harness();

      const first = await awake({ ...env, ACCESS_AUD: AUD }, { [ACCESS_TOKEN_HEADER]: await token() });
      expect(first.status).toBe(200);
      expect(certCalls(certsFetch)).toBe(1);

      vi.setSystemTime(NOW_S * 1000 + (ACCESS_CERTS_TTL_SECONDS + 1) * 1000);
      certsFetch.mockImplementation(
        (url: string) => Promise.resolve(new Response(`no keys at ${url}`, { status: 503 })),
      );
      const later = await token({ exp: NOW_S + ACCESS_CERTS_TTL_SECONDS + 120 });
      const second = await awake({ ...env, ACCESS_AUD: AUD }, { [ACCESS_TOKEN_HEADER]: later });

      expect(second.status).toBe(200);
      expect(site).toHaveBeenCalledTimes(2);
      expect(certCalls(certsFetch)).toBe(2);
    });

    it("#6691 a failed first download refuses, holds nothing, and the next check downloads again", async () => {
      const certsFetch = accessUp();
      const { env, site } = harness();
      certsFetch.mockImplementationOnce(() => Promise.resolve(new Response("no keys", { status: 503 })));

      const refused = await awake({ ...env, ACCESS_AUD: AUD }, { [ACCESS_TOKEN_HEADER]: await token() });
      const passed = await awake({ ...env, ACCESS_AUD: AUD }, { [ACCESS_TOKEN_HEADER]: await token() });

      expect(refused.status).toBe(403);
      expect(passed.status).toBe(200);
      expect(site).toHaveBeenCalledTimes(1);
      expect(certCalls(certsFetch)).toBe(2);
    });

    it("#6691 a request that meets a failing refetch falls back to the held keys", async () => {
      const certsFetch = accessUp();
      const { env, site } = harness();
      const first = await awake({ ...env, ACCESS_AUD: AUD }, { [ACCESS_TOKEN_HEADER]: await token() });
      expect(first.status).toBe(200);

      vi.setSystemTime(NOW_S * 1000 + (ACCESS_CERTS_TTL_SECONDS + 1) * 1000);
      let fail: (answer: Response) => void = () => {};
      certsFetch.mockImplementation(
        () =>
          new Promise<Response>((resolve) => {
            fail = resolve;
          }),
      );
      const later = await token({ exp: NOW_S + ACCESS_CERTS_TTL_SECONDS + 120 });
      const opened = awake({ ...env, ACCESS_AUD: AUD }, { [ACCESS_TOKEN_HEADER]: later });
      const joined = awake({ ...env, ACCESS_AUD: AUD }, { [ACCESS_TOKEN_HEADER]: later });
      await vi.waitFor(() => expect(certCalls(certsFetch)).toBe(2));
      fail(new Response("no keys", { status: 503 }));

      expect((await opened).status).toBe(200);
      expect((await joined).status).toBe(200);
      expect(site).toHaveBeenCalledTimes(3);
      expect(certCalls(certsFetch)).toBe(2);
    });
  });
});
