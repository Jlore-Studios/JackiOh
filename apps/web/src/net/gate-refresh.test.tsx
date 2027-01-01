// Session renewal at the gate (https://github.com/Jlore-Studios/JackiOh/blob/9c9bcbd99ad3e395f5e98cd62309f5993e6f438a/docs/polish/5-sign-in.md, B32, B33, R194): a near-expiry or refused
// token renews once; refusal ends the session, network failure keeps it, and fixtures never renew.

import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  AUTH_SESSION_REFRESH_MARGIN_SECONDS,
  AUTH_SESSION_RENEWAL_FLOOR_SECONDS,
} from "@jackioh/server-config";
import { clearConsumedAuthRedirect } from "../auth/redirect.ts";
import { loginTestid } from "../auth/testids.ts";
import { at, jsonResponse, meBody } from "../test/stubServer.ts";
import { AUTH_NOTICES } from "./auth.ts";
import { loginPath, loginReasonOf, paths } from "./navigate.ts";
import { E2E_SESSION_STORAGE_KEY, SESSION_STORAGE_KEY, readSession } from "./session.ts";
import { flush } from "../test/flush.ts";

const { App, Gated, redirectFor } = await import("../main.tsx");

const URL_ = "https://project.supabase.co";
const KEY = "sb_publishable_test";
const OLD = "access-old";
const NEW = "access-new";
const OLD_REFRESH = "refresh-old";
const NEW_REFRESH = "refresh-new";
const NEW_EXPIRES_AT_S = 2_000_000_000;
const MARGIN_MS = AUTH_SESSION_REFRESH_MARGIN_SECONDS * 1000;
const FLOOR_MS = AUTH_SESSION_RENEWAL_FLOOR_SECONDS * 1000;

/** A lazily loaded route plus several round trips can outrun the 1 s default under load. */
const SLOW = { timeout: 5_000 } as const;
/** A test that waits `SLOW` more than once needs more than vitest's 5 s default for the whole test. */
const SLOW_TEST = { timeout: 30_000 } as const;

// Stubbed API and provider

type Call = { url: string; token: string | null; body: unknown };
type Reply = { status: number; body?: unknown } | "reject" | "hang";

const UNAUTHORIZED = { status: 401, body: { error: { code: "unauthorized", message: "sign in first" } } };

const RENEWED = {
  status: 200,
  body: {
    access_token: NEW,
    refresh_token: NEW_REFRESH,
    expires_at: NEW_EXPIRES_AT_S,
    expires_in: 3600,
    token_type: "bearer",
    user: { id: "user-1" },
  },
};

type Server = {
  me: (token: string | null) => Reply;
  refresh: () => Reply;
};

function toReply(reply: Reply): Promise<Response> {
  if (reply === "reject") return Promise.reject(new TypeError("Failed to fetch"));
  if (reply === "hang") return new Promise<Response>(() => {});
  return Promise.resolve(jsonResponse(reply.status, reply.body));
}

function serve(server: Server): { meCalls: Call[]; refreshCalls: Call[] } {
  const meCalls: Call[] = [];
  const refreshCalls: Call[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn((input: unknown, init?: RequestInit) => {
      const url = typeof input === "string" ? input : String((input as URL).href ?? input);
      const authorization = new Headers(init?.headers).get("authorization");
      const token = authorization?.startsWith("Bearer ") ? authorization.slice("Bearer ".length) : null;
      const body = typeof init?.body === "string" ? (JSON.parse(init.body) as unknown) : undefined;
      if (url.endsWith("/api/auth/me")) {
        meCalls.push({ url, token, body });
        return toReply(server.me(token));
      }
      if (url.startsWith(`${URL_}/auth/v1/token`) && url.includes("grant_type=refresh_token")) {
        refreshCalls.push({ url, token, body });
        return toReply(server.refresh());
      }
      if (url.startsWith(`${URL_}/auth/v1/logout`)) return toReply({ status: 204 });
      return toReply({ status: 404, body: { error: { code: "not_found", message: `no stub for ${url}` } } });
    }),
  );
  return { meCalls, refreshCalls };
}

function acceptsOnlyNew(token: string | null): Reply {
  return token === NEW ? { status: 200, body: meBody() } : UNAUTHORIZED;
}

function store(session: { accessToken: string; refreshToken?: string | null; expiresAt?: number | null }): void {
  window.localStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify(session));
}

function renderGated(): void {
  render(
    <Gated>
      {(account) => <p data-testid="opened">{account.token}</p>}
    </Gated>,
  );
}

beforeEach(() => {
  vi.stubEnv("VITE_SUPABASE_URL", URL_);
  vi.stubEnv("VITE_SUPABASE_PUBLISHABLE_KEY", KEY);
  window.localStorage.clear();
  clearConsumedAuthRedirect();
  at("/decks");
});

afterEach(() => {
  cleanup();
  vi.unstubAllEnvs();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

// B32: renew once, retry once

describe("R194 B32 renewal", () => {
  it("R194 a 401 from /api/auth/me renews once and retries with the new token", async () => {
    store({ accessToken: OLD, refreshToken: OLD_REFRESH, expiresAt: Date.now() + 60 * MARGIN_MS });
    const { meCalls, refreshCalls } = serve({ me: acceptsOnlyNew, refresh: () => RENEWED });
    renderGated();

    expect((await screen.findByTestId("opened", undefined, SLOW)).textContent).toBe(NEW);
    expect(refreshCalls).toHaveLength(1);
    expect(refreshCalls[0]?.body).toEqual({ refresh_token: OLD_REFRESH });
    expect(meCalls[0]?.token).toBe(OLD);
    expect(meCalls.at(-1)?.token).toBe(NEW);
    // `expires_in` from now, on this device's clock (R194), not the provider's `expires_at`.
    expect(readSession()).toMatchObject({ accessToken: NEW, refreshToken: NEW_REFRESH });
    expect(readSession()?.expiresAt).toBeGreaterThan(Date.now() + 3500 * 1000);
  });

  it("R194 a session inside the margin is renewed, and the read carries the new token", async () => {
    store({ accessToken: OLD, refreshToken: OLD_REFRESH, expiresAt: Date.now() + MARGIN_MS - 5_000 });
    const { meCalls, refreshCalls } = serve({
      me: (token) => (token === null ? UNAUTHORIZED : { status: 200, body: meBody() }),
      refresh: () => RENEWED,
    });
    renderGated();

    expect((await screen.findByTestId("opened", undefined, SLOW)).textContent).toBe(NEW);
    expect(refreshCalls).toHaveLength(1);
    expect(meCalls.at(-1)?.token).toBe(NEW);
    expect(readSession()?.accessToken).toBe(NEW);
  });

  it("R194 a session already past its expiry is renewed", async () => {
    store({ accessToken: OLD, refreshToken: OLD_REFRESH, expiresAt: Date.now() - 60_000 });
    const { refreshCalls } = serve({ me: acceptsOnlyNew, refresh: () => RENEWED });
    renderGated();
    expect((await screen.findByTestId("opened", undefined, SLOW)).textContent).toBe(NEW);
    expect(refreshCalls).toHaveLength(1);
  });

  it("R194 a session well outside the margin is not renewed", async () => {
    store({ accessToken: OLD, refreshToken: OLD_REFRESH, expiresAt: Date.now() + MARGIN_MS + 10 * 60_000 });
    const { refreshCalls } = serve({
      me: () => ({ status: 200, body: meBody() }),
      refresh: () => RENEWED,
    });
    renderGated();
    expect((await screen.findByTestId("opened", undefined, SLOW)).textContent).toBe(OLD);
    expect(refreshCalls).toHaveLength(0);
    expect(readSession()?.accessToken).toBe(OLD);
  });

  it("R194 a renewal timer that comes due before the clock says it should still renews, a moment later", SLOW_TEST, async () => {
    // Node's cached event-loop clock can run a timer before `Date.now()` reaches its deadline.
    const lead = 300;
    store({ accessToken: OLD, refreshToken: OLD_REFRESH, expiresAt: Date.now() + MARGIN_MS + lead });
    const { refreshCalls } = serve({
      me: () => ({ status: 200, body: meBody() }),
      refresh: () => RENEWED,
    });
    const realSetTimeout = window.setTimeout.bind(window);
    const realNow = Date.now.bind(Date);
    let early = false;
    vi.spyOn(window, "setTimeout").mockImplementation(((handler: TimerHandler, ms?: number, ...args: unknown[]) => {
      if (!early && typeof handler === "function" && typeof ms === "number" && ms > 0 && ms <= lead) {
        early = true;
        return realSetTimeout(() => {
          const now = vi.spyOn(Date, "now").mockImplementation(() => realNow() - 80);
          try {
            (handler as () => void)();
          } finally {
            now.mockRestore();
          }
        }, ms);
      }
      return realSetTimeout(handler, ms, ...args);
    }) as typeof window.setTimeout);
    renderGated();

    expect((await screen.findByTestId("opened", undefined, SLOW)).textContent).toBe(OLD);
    await waitFor(() => {
      expect(refreshCalls).toHaveLength(1);
    }, SLOW);
    expect(early).toBe(true);
    await waitFor(() => {
      expect(readSession()?.accessToken).toBe(NEW);
    }, SLOW);
  });

  it("R194 renews once only: a renewed token that is also refused is not renewed again", async () => {
    store({ accessToken: OLD, refreshToken: OLD_REFRESH, expiresAt: Date.now() + 60 * MARGIN_MS });
    const { meCalls, refreshCalls } = serve({ me: () => UNAUTHORIZED, refresh: () => RENEWED });
    renderGated();

    await waitFor(() => {
      expect(meCalls.some((call) => call.token === NEW)).toBe(true);
    }, SLOW);
    await flush();
    expect(refreshCalls).toHaveLength(1);
    expect(meCalls.filter((call) => call.token === NEW)).toHaveLength(1);
    expect(screen.queryByTestId("opened")).toBeNull();
  });

  it.each([
    ["after its 401", 60 * MARGIN_MS],
    ["before the read", MARGIN_MS / 2],
  ])("R194 a session renewed %s that the API still refuses has ended, and the sign-in screen says so", async (_, left) => {
    store({ accessToken: OLD, refreshToken: OLD_REFRESH, expiresAt: Date.now() + left });
    const { refreshCalls } = serve({ me: () => UNAUTHORIZED, refresh: () => RENEWED });
    render(<App />);

    await screen.findByTestId(loginTestid.sessionExpired, undefined, SLOW);
    expect(readSession()).toBeNull();
    expect(refreshCalls).toHaveLength(1);
    expect(vi.mocked(fetch).mock.calls.filter(([url]) => String(url).includes("/auth/v1/logout"))).toHaveLength(1);
  });

  it("R194 two gated screens renewing at once send one refresh request", async () => {
    store({ accessToken: OLD, refreshToken: OLD_REFRESH, expiresAt: Date.now() + 60 * MARGIN_MS });
    const releases: (() => void)[] = [];
    const { refreshCalls } = serve({ me: acceptsOnlyNew, refresh: () => "hang" });
    // Hold the provider's answer until both screens ask.
    vi.stubGlobal(
      "fetch",
      vi.fn((input: unknown, init?: RequestInit) => {
        const url = typeof input === "string" ? input : String((input as URL).href ?? input);
        const authorization = new Headers(init?.headers).get("authorization");
        const token = authorization?.startsWith("Bearer ") ? authorization.slice("Bearer ".length) : null;
        if (url.endsWith("/api/auth/me")) return toReply(acceptsOnlyNew(token));
        if (url.includes("grant_type=refresh_token")) {
          refreshCalls.push({ url, token, body: undefined });
          return new Promise<Response>((resolve) => {
            releases.push(() => {
              resolve(jsonResponse(RENEWED.status, RENEWED.body));
            });
          });
        }
        return toReply({ status: 404, body: {} });
      }),
    );

    render(
      <>
        <Gated>{(account) => <p data-testid="opened-a">{account.token}</p>}</Gated>
        <Gated>{(account) => <p data-testid="opened-b">{account.token}</p>}</Gated>
      </>,
    );

    await waitFor(() => {
      expect(refreshCalls.length).toBeGreaterThan(0);
    }, SLOW);
    // Both screens have asked `/api/auth/me` and heard 401 before the provider answers. R3206000: the
    // two reads are one request, which both hear.
    await waitFor(() => {
      expect(vi.mocked(fetch).mock.calls.filter(([input]) => String(input).endsWith("/api/auth/me"))).toHaveLength(1);
    }, SLOW);
    await flush();
    for (const release of releases) release();

    expect((await screen.findByTestId("opened-a", undefined, SLOW)).textContent).toBe(NEW);
    expect((await screen.findByTestId("opened-b", undefined, SLOW)).textContent).toBe(NEW);
    expect(refreshCalls).toHaveLength(1);
  });

  it.each([
    ["the provider cannot be reached", "reject" as Reply],
    ["the provider fails", { status: 503, body: {} } as Reply],
  ] as const)("R194 when %s, the gate shows its error and keeps the session", async (_name, reply) => {
    store({ accessToken: OLD, refreshToken: OLD_REFRESH, expiresAt: Date.now() + 60 * MARGIN_MS });
    serve({ me: acceptsOnlyNew, refresh: () => reply });
    renderGated();

    expect(await screen.findByTestId("gate-error", undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByTestId("opened")).toBeNull();
    expect(readSession()?.accessToken).toBe(OLD);
    expect(readSession()?.refreshToken).toBe(OLD_REFRESH);
    expect(window.location.pathname).toBe(paths.decks);
  });
});

// A renewal that fails on an open screen is tried again, with no event but the timer or the network's return.

const INVALID_GRANT = { status: 400, body: { error: "invalid_grant", error_description: "Invalid Refresh Token" } };

/** Each renewal its own pair, so a second renewal is told apart from the first. */
function renewedPair(count: number): Reply {
  return {
    status: 200,
    body: { ...RENEWED.body, access_token: `access-${String(count)}`, refresh_token: `refresh-${String(count)}` },
  };
}

describe("R194 a renewal that fails on an open screen", () => {
  /** How long after the screen opens the token falls due for renewal. */
  const LEAD_MS = 1_000;

  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval", "Date"] });
  });

  afterEach(() => {
    cleanup();
    vi.useRealTimers();
  });

  /** A second at a time: React runs a re-read's effect when `act` ends, so one long `act` would hold it. */
  async function advance(ms: number): Promise<void> {
    let left = ms;
    do {
      await act(async () => {
        await vi.advanceTimersByTimeAsync(Math.min(left, 1_000));
      });
      left -= 1_000;
    } while (left > 0);
  }

  async function dispatchOnline(): Promise<void> {
    await act(async () => {
      window.dispatchEvent(new Event("online"));
      await vi.advanceTimersByTimeAsync(0);
    });
  }

  /**
   * A gated screen whose token falls due `LEAD_MS` from now. `provider` answers the nth renewal (from 1);
   * `calls` holds when each was asked, in ms after the first fell due.
   */
  async function openScreen(provider: (call: number) => Reply): Promise<{ calls: number[] }> {
    const due = Date.now() + LEAD_MS;
    store({ accessToken: OLD, refreshToken: OLD_REFRESH, expiresAt: due + MARGIN_MS });
    const calls: number[] = [];
    serve({
      me: () => ({ status: 200, body: meBody() }),
      refresh: () => {
        calls.push(Date.now() - due);
        return provider(calls.length);
      },
    });
    renderGated();
    await advance(0);
    expect(screen.getByTestId("opened").textContent).toBe(OLD);
    return { calls };
  }

  it("R194 a timed renewal that fails on the network is tried again at the floor, and the new token reaches the session and the screen", async () => {
    const { calls } = await openScreen((call) => (call === 1 ? "reject" : RENEWED));
    await advance(LEAD_MS);
    expect(calls).toEqual([0]);

    await advance(FLOOR_MS - 1);
    expect(calls).toEqual([0]);
    expect(screen.getByTestId("opened").textContent).toBe(OLD);
    expect(screen.queryByTestId("gate-error")).toBeNull();

    await advance(1);
    expect(calls).toEqual([0, FLOOR_MS]);
    expect(readSession()?.accessToken).toBe(NEW);
    expect(screen.getByTestId("opened").textContent).toBe(NEW);
  });

  it("R194 the network coming back tries a failed renewal again at once, but never inside the floor", async () => {
    const { calls } = await openScreen(() => "reject");
    // Past the expiry, the try at `MARGIN_MS` waits two floors for the next.
    await advance(LEAD_MS + MARGIN_MS);
    expect(calls.at(-1)).toBe(MARGIN_MS);

    await advance(FLOOR_MS + 1_000);
    await dispatchOnline();
    const back = MARGIN_MS + FLOOR_MS + 1_000;
    expect(calls.at(-1)).toBe(back);

    const count = calls.length;
    await advance(1_000);
    await dispatchOnline();
    expect(calls).toHaveLength(count);
    await advance(FLOOR_MS - 1_000 - 1);
    expect(calls).toHaveLength(count);
    await advance(1);
    expect(calls.at(-1)).toBe(back + FLOOR_MS);
  });

  it("R194 a retry the provider refuses signs the player out once and stops", async () => {
    const { calls } = await openScreen((call) => (call === 1 ? "reject" : INVALID_GRANT));
    await advance(LEAD_MS + FLOOR_MS);
    expect(calls).toEqual([0, FLOOR_MS]);
    expect(readSession()).toBeNull();
    expect(window.location.pathname).toBe(paths.login);
    expect(window.location.search).toBe("?reason=expired");

    await advance(5 * 60_000);
    await dispatchOnline();
    expect(calls).toEqual([0, FLOOR_MS]);
  });

  it("R194 a renewal that works after a failure leaves one timer, for the new expiry", async () => {
    const { calls } = await openScreen((call) => (call === 1 ? "reject" : renewedPair(call)));
    await advance(LEAD_MS + FLOOR_MS);
    expect(screen.getByTestId("opened").textContent).toBe("access-2");
    const nextDue = (readSession()?.expiresAt ?? 0) - MARGIN_MS;

    await advance(nextDue - Date.now() - 1);
    expect(calls).toHaveLength(2);
    await advance(1);
    expect(calls).toHaveLength(3);
    expect(screen.getByTestId("opened").textContent).toBe("access-3");
  });

  it("R194 while the provider stays down the tries space out to a minute", async () => {
    const { calls } = await openScreen(() => "reject");
    await advance(LEAD_MS + 240_000);
    const seconds = [0, 10, 20, 30, 40, 50, 60, 80, 120, 180, 240];
    expect(calls).toEqual(seconds.map((second) => second * 1000));
    expect(screen.getByTestId("opened").textContent).toBe(OLD);
    expect(readSession()?.refreshToken).toBe(OLD_REFRESH);
  });
});

// B33: a refused renewal ends the session and /login says so

describe("R194 B33 a refused renewal", () => {
  it.each([
    ["invalid_grant", { status: 400, body: { error: "invalid_grant", error_description: "Invalid Refresh Token" } }],
    ["refresh_token_already_used", { status: 400, body: { error_code: "refresh_token_already_used" } }],
    ["a 401", { status: 401, body: {} }],
  ] as const)(
    "R194 %s clears the session and lands on /login?reason=expired with the notice",
    async (_name, reply) => {
      store({ accessToken: OLD, refreshToken: OLD_REFRESH, expiresAt: Date.now() + 60 * MARGIN_MS });
      const { refreshCalls } = serve({ me: acceptsOnlyNew, refresh: () => reply });
      render(<App />);

      await waitFor(() => {
        expect(window.location.pathname).toBe(paths.login);
      }, SLOW);
      expect(window.location.search).toBe("?reason=expired");
      expect(refreshCalls).toHaveLength(1);
      expect(readSession()).toBeNull();
      expect(window.localStorage.getItem(SESSION_STORAGE_KEY)).toBeNull();

      const notice = await screen.findByTestId(loginTestid.sessionExpired, undefined, SLOW);
      expect(notice.textContent).toContain(AUTH_NOTICES.sessionExpired);
    },
  );

  it("R194 a session with no refresh token is never renewed: a 401 goes to plain /login", async () => {
    window.localStorage.setItem(E2E_SESSION_STORAGE_KEY, JSON.stringify({ accessToken: "e2e-stale" }));
    const { refreshCalls } = serve({ me: () => UNAUTHORIZED, refresh: () => RENEWED });
    render(<App />);

    await waitFor(() => {
      expect(window.location.pathname).toBe(paths.login);
    }, SLOW);
    expect(window.location.search).toBe("");
    expect(refreshCalls).toHaveLength(0);
    await screen.findByTestId(loginTestid.submit, undefined, SLOW);
    expect(screen.queryByTestId(loginTestid.sessionExpired)).toBeNull();
  });

  it("R194 a fixture session near a nominal expiry is still never renewed", async () => {
    window.localStorage.setItem(
      E2E_SESSION_STORAGE_KEY,
      JSON.stringify({ accessToken: "e2e-token", refreshToken: null, expiresAt: Date.now() - 1_000 }),
    );
    const { refreshCalls } = serve({ me: () => ({ status: 200, body: meBody() }), refresh: () => RENEWED });
    renderGated();
    expect((await screen.findByTestId("opened", undefined, SLOW)).textContent).toBe("e2e-token");
    expect(refreshCalls).toHaveLength(0);
  });
});

// B33: redirect target without the DOM

describe("R194 B33 where an ended session is sent", () => {
  it("R194 redirectFor sends an expired account to /login?reason=expired and a plain one to /login", () => {
    expect(redirectFor({ kind: "anonymous", reason: "expired" }, false)).toBe(loginPath({ reason: "expired" }));
    expect(redirectFor({ kind: "anonymous", reason: "expired" }, true)).toBe(loginPath({ reason: "expired" }));
    expect(redirectFor({ kind: "anonymous" }, false)).toBe(paths.login);
  });

  it("B33 loginPath puts only the reason or the mode in the query", () => {
    expect(loginPath()).toBe("/login");
    expect(loginPath({})).toBe("/login");
    expect(loginPath({ reason: "expired" })).toBe("/login?reason=expired");
    expect(loginPath({ mode: "forgot" })).toBe("/login?mode=forgot");
  });

  it("B33 loginReasonOf reads exactly expired, and nothing else", () => {
    expect(loginReasonOf("?reason=expired")).toBe("expired");
    expect(loginReasonOf("?reason=Expired")).toBeNull();
    expect(loginReasonOf("?reason=expired2")).toBeNull();
    expect(loginReasonOf("?reason=")).toBeNull();
    expect(loginReasonOf("")).toBeNull();
  });
});
