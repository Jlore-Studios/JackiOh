// `/activate` (R10423000): Cloudflare's check makes a pending account active with no press; what stands in its way
// is said as the server says it, and only a press tries again (R10423001).

import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { activateTestid } from "../auth/testids.ts";
import { ApiRequestError, activateAccount, getActivation, getMe, type MeResponse } from "../net/api.ts";
import { AUTH_NOTICES } from "../net/auth.ts";
import { paths } from "../net/navigate.ts";
import { E2E_SESSION_STORAGE_KEY, SESSION_STORAGE_KEY } from "../net/session.ts";
import { flushMicrotasks } from "../test/flush.ts";
import { expectOneLanguage } from "../test/oneLanguage.ts";
import { expectOnePageTitle } from "../test/pageTitle.ts";
import { meBody } from "../test/stubServer.ts";
import { GOOD_TOKEN, SITE_KEY, stubTurnstile, type TurnstileStub } from "../test/turnstile.ts";
import ActivateRoute from "./activate.tsx";
import { navTestid } from "./nav.tsx";

vi.mock("../net/api.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/api.ts")>();
  return { ...actual, getMe: vi.fn(), getActivation: vi.fn(), activateAccount: vi.fn() };
});

const TOKEN = "e2e-token-pending";
const EMAIL = "player@example.test";
const PENDING = meBody({ profile: { id: "p", status: "pending" } });
const ACTIVE = meBody({ profile: { id: "p", status: "active" } });

let turnstile: TurnstileStub;

beforeEach(() => {
  window.localStorage.clear();
  window.localStorage.setItem(E2E_SESSION_STORAGE_KEY, JSON.stringify({ accessToken: TOKEN }));
  window.history.replaceState(null, "", paths.activate);
  vi.mocked(getActivation).mockResolvedValue({ siteKey: SITE_KEY, paused: false });
  vi.mocked(activateAccount).mockResolvedValue({ status: "active" });
  turnstile = stubTurnstile();
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  vi.unstubAllGlobals();
  vi.unstubAllEnvs();
});

async function mount(me: MeResponse = PENDING, token = TOKEN) {
  const view = render(<ActivateRoute account={{ token, me }} />);
  await flushMicrotasks();
  return view;
}

function refusal(status: number, code: string, message: string, details?: unknown): ApiRequestError {
  return new ApiRequestError(status, { code, message, ...(details === undefined ? {} : { details }) });
}

function providerStub(): { path: string; method: string; auth: string | null; body: unknown; search: URLSearchParams }[] {
  vi.stubEnv("VITE_SUPABASE_URL", "https://project.supabase.co");
  vi.stubEnv("VITE_SUPABASE_PUBLISHABLE_KEY", "sb_publishable_test");
  const sent: ReturnType<typeof providerStub> = [];
  vi.stubGlobal(
    "fetch",
    vi.fn((input: unknown, init?: RequestInit) => {
      const url = new URL(String(input));
      sent.push({
        path: url.pathname,
        method: (init?.method ?? "GET").toUpperCase(),
        auth: new Headers(init?.headers).get("authorization"),
        body: typeof init?.body === "string" ? JSON.parse(init.body) : undefined,
        search: url.searchParams,
      });
      return Promise.resolve(Response.json({ id: "user-1" }));
    }),
  );
  return sent;
}

describe("a pending account that owes nothing", () => {
  it("R10423000 is activated once the check passes, with no press, and offered the way to play", async () => {
    await mount();
    expect(turnstile.drawn).toHaveLength(1);
    expect(turnstile.drawn[0]?.sitekey).toBe(SITE_KEY);
    expect(activateAccount).not.toHaveBeenCalled();
    const announced = vi.fn();
    window.addEventListener("jackioh:account-changed", announced);

    await turnstile.pass();
    expect(await screen.findByTestId(activateTestid.done)).toBeInTheDocument();
    window.removeEventListener("jackioh:account-changed", announced);
    expect(vi.mocked(activateAccount).mock.calls).toEqual([[TOKEN, GOOD_TOKEN]]);
    expect(announced, "the gate reads the account again").toHaveBeenCalledTimes(1);
    expect(screen.getByTestId(activateTestid.goToPlay)).toHaveAttribute("href", paths.play);
    expect(screen.queryByTestId(activateTestid.widget)).toBeNull();
  });

  it("R3223000 the screen has one visible h1, the PageTitle", async () => {
    await mount();
    expectOnePageTitle("One last check");
  });

  it("R10423000 an account already active goes to the Play page and never meets the check", async () => {
    await mount(ACTIVE);
    expect(window.location.pathname).toBe(paths.play);
    expect(getActivation).not.toHaveBeenCalled();
    expect(turnstile.drawn).toHaveLength(0);
  });
});

describe("a check that does not pass", () => {
  it.each([
    ["a refused token", refusal(403, "check_failed", "The check didn't pass. Try it again.")],
    ["no answer from Cloudflare", refusal(503, "unavailable", "We couldn't run the check right now.")],
  ])("R10423001 %s is said in the server's words, and Try again is a new check", async (_what, cause) => {
    vi.mocked(activateAccount).mockRejectedValueOnce(cause);
    await mount();
    await turnstile.pass("spent");
    expect(await screen.findByTestId(activateTestid.error)).toHaveTextContent(cause.message);
    await flushMicrotasks();
    expect(turnstile.drawn, "never by itself").toHaveLength(1);
    expect(turnstile.removed).toEqual(["widget-1"]);

    fireEvent.click(screen.getByTestId(activateTestid.retry));
    await flushMicrotasks();
    expect(turnstile.drawn).toHaveLength(2);
    await turnstile.pass("fresh");
    expect(await screen.findByTestId(activateTestid.done)).toBeInTheDocument();
    expect(vi.mocked(activateAccount).mock.calls.map(([, token]) => token)).toEqual(["spent", "fresh"]);
  });

  it("R10423001 a widget that fails sends nothing and offers another try", async () => {
    await mount();
    await turnstile.fail();
    expect(screen.getByTestId(activateTestid.error)).toHaveTextContent("The check didn't finish. Try again.");
    expect(activateAccount).not.toHaveBeenCalled();
    fireEvent.click(screen.getByTestId(activateTestid.retry));
    await flushMicrotasks();
    expect(turnstile.drawn).toHaveLength(2);
  });

  it("R10423001 with no site key it draws no widget, says so, and asks the server again on a press", async () => {
    vi.mocked(getActivation).mockResolvedValueOnce({ siteKey: null, paused: false });
    await mount();
    expect(screen.getByTestId(activateTestid.error)).toHaveTextContent("Your account is saved; try again in a moment.");
    expect(turnstile.drawn).toHaveLength(0);
    fireEvent.click(screen.getByTestId(activateTestid.retry));
    await flushMicrotasks();
    expect(turnstile.drawn).toHaveLength(1);
  });

  it("R10423001 a read that fails is said, and a press reads again", async () => {
    vi.mocked(getActivation).mockRejectedValueOnce(refusal(500, "internal", "something went wrong"));
    await mount();
    expect(screen.getByTestId(activateTestid.error)).toHaveTextContent("something went wrong");
    fireEvent.click(screen.getByTestId(activateTestid.retry));
    await flushMicrotasks();
    expect(turnstile.drawn).toHaveLength(1);
  });

  it("R10423002 R192 the address limit says how long, and holds Try again until then", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "Date"] });
    try {
      vi.mocked(activateAccount).mockRejectedValueOnce(
        refusal(429, "rate_limited", "Too many new accounts from this network.", { retryAfterMs: 3_600_000 }),
      );
      await mount();
      await turnstile.pass();
      await flushMicrotasks();
      expect(screen.getByTestId(activateTestid.error)).toHaveTextContent("Too many new accounts from this network.");
      expect(screen.getByTestId(activateTestid.rateLimited)).toHaveTextContent("about an hour");
      expect(screen.getByTestId(activateTestid.retry)).toBeDisabled();

      vi.setSystemTime(Date.now() + 3_600_001);
      fireEvent(window, new Event("focus"));
      expect(screen.getByTestId(activateTestid.retry)).toBeEnabled();
      expect(screen.queryByTestId(activateTestid.rateLimited)).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it.each([
    ["before the check", () => vi.mocked(getActivation).mockResolvedValueOnce({ siteKey: SITE_KEY, paused: true }), 0],
    ["after it", () => vi.mocked(activateAccount).mockRejectedValueOnce(refusal(503, "sign_ups_paused", "paused")), 1],
  ] as const)("R10423003 sign-ups paused %s say so, not an outage", async (_when, arrange, drawn) => {
    arrange();
    await mount();
    if (drawn > 0) await turnstile.pass();
    expect(await screen.findByTestId(activateTestid.paused)).toHaveTextContent("New sign-ups are paused right now.");
    expect(turnstile.drawn).toHaveLength(drawn);
    expect(screen.queryByTestId(activateTestid.error)).toBeNull();
    fireEvent.click(screen.getByTestId(activateTestid.retry));
    await flushMicrotasks();
    expect(turnstile.drawn).toHaveLength(drawn + 1);
  });

  describe("R10423000 R757001 an account that is not as the page read it", () => {
    it.each(["consent_owed", "account_banned"])("%s has the gate read the account again", async (code) => {
      vi.mocked(activateAccount).mockRejectedValueOnce(refusal(403, code, "no"));
      const announced = vi.fn();
      window.addEventListener("jackioh:account-changed", announced);
      await mount();
      await turnstile.pass();
      await waitFor(() => {
        expect(announced).toHaveBeenCalledTimes(1);
      });
      window.removeEventListener("jackioh:account-changed", announced);
    });
  });
});

describe("R194 an activation the API refuses as unauthorized", () => {
  function signedInWithRefresh(status: number, body: unknown): string[] {
    vi.stubEnv("VITE_SUPABASE_URL", "https://project.supabase.co");
    vi.stubEnv("VITE_SUPABASE_PUBLISHABLE_KEY", "sb_publishable_test");
    window.localStorage.clear();
    window.localStorage.setItem(
      SESSION_STORAGE_KEY,
      JSON.stringify({ accessToken: "old", refreshToken: "r-old", expiresAt: Date.now() + 2 * 3_600_000 }),
    );
    const refreshes: string[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn((input: unknown) => {
        refreshes.push(String(input));
        return Promise.resolve(Response.json(body, { status }));
      }),
    );
    vi.mocked(activateAccount).mockImplementation((bearer) =>
      bearer === "old" ? Promise.reject(refusal(401, "unauthorized", "sign in first")) : Promise.resolve({ status: "active" }),
    );
    return refreshes;
  }

  it("R194 renews the session once and sends the same token again with the new one", async () => {
    const refreshes = signedInWithRefresh(200, { access_token: "new", refresh_token: "r-new", expires_at: 2_000_000_000 });
    await mount(PENDING, "old");
    await turnstile.pass();
    await screen.findByTestId(activateTestid.done);
    expect(vi.mocked(activateAccount).mock.calls).toEqual([
      ["old", GOOD_TOKEN],
      ["new", GOOD_TOKEN],
    ]);
    expect(refreshes.filter((url) => url.includes("grant_type=refresh_token"))).toHaveLength(1);
    expect(screen.queryByText("sign in first")).toBeNull();
  });

  it("R194 a renewal the provider refuses ends the session and says so on the sign-in screen", async () => {
    signedInWithRefresh(400, { error_code: "refresh_token_not_found" });
    await mount(PENDING, "old");
    await turnstile.pass();
    await waitFor(() => {
      expect(window.location.pathname).toBe(paths.login);
    });
    expect(new URLSearchParams(window.location.search).get("reason")).toBe("expired");
  });
});

describe("the ways out", () => {
  it.each([
    ["while the check runs", () => {}],
    ["while sign-ups are paused", () => vi.mocked(getActivation).mockResolvedValue({ siteKey: SITE_KEY, paused: true })],
  ] as const)("B23 %s: Back, the account's email, Sign out and a game that needs no account", async (_when, arrange) => {
    arrange();
    await mount();
    expect(screen.getByTestId(navTestid.back)).toHaveClass("top-bar-button", "top-bar-button--text");
    expect(screen.getByTestId(activateTestid.accountEmail)).toHaveTextContent(EMAIL);
    expect(screen.getByTestId(activateTestid.signOut)).toHaveClass("top-bar-button", "top-bar-button--text");
    fireEvent.click(screen.getByTestId(activateTestid.playAi));
    expect(window.location.pathname).toBe(paths.practice);
  });

  it("B23 Sign out clears both session keys and loads the landing page", async () => {
    window.localStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify({ accessToken: TOKEN }));
    await mount();
    const loads: (string | null)[][] = [];
    vi.stubGlobal("location", {
      ...window.location,
      assign: (to: string | URL) => {
        const kept = [SESSION_STORAGE_KEY, E2E_SESSION_STORAGE_KEY].map((key) => window.localStorage.getItem(key));
        loads.push([String(to), ...kept]);
      },
    });
    fireEvent.click(screen.getByTestId(activateTestid.signOut));
    expect(loads).toEqual([[paths.landing, null, null]]);
  });
});

describe("an account whose email is not confirmed", () => {
  it("R10423000 meets no check: it resends the email, checks again, and goes on once confirmed", async () => {
    const sent = providerStub();
    vi.mocked(getMe).mockResolvedValue({ ...PENDING, emailVerified: false });
    await mount({ ...PENDING, emailVerified: false });

    expect(screen.getByTestId(activateTestid.unverified)).toHaveTextContent(EMAIL);
    expect(getActivation).not.toHaveBeenCalled();
    expect(turnstile.drawn).toHaveLength(0);

    fireEvent.click(screen.getByTestId(activateTestid.resend));
    expect((await screen.findByTestId(activateTestid.resendNotice)).textContent).toBe(AUTH_NOTICES.resendSent);
    // R323: resend includes a PKCE challenge.
    expect(sent.map(({ path, body }) => ({ path, body }))).toEqual([
      {
        path: "/auth/v1/resend",
        body: {
          type: "signup",
          email: EMAIL,
          code_challenge: expect.stringMatching(/^[A-Za-z0-9_-]{43}$/u),
          code_challenge_method: "s256",
        },
      },
    ]);
    // R192: wait out the provider's resend interval.
    expect(screen.getByTestId(activateTestid.resend)).toBeDisabled();

    fireEvent.click(screen.getByTestId(activateTestid.checkAgain));
    expect(screen.getByTestId(activateTestid.checkAgain)).toHaveTextContent("Checking…");
    await waitFor(() => {
      expect(screen.getByTestId(activateTestid.checkResult)).toHaveAttribute("data-result", "unchanged");
    });
    vi.mocked(getMe).mockRejectedValueOnce(new TypeError("Failed to fetch"));
    fireEvent.click(screen.getByTestId(activateTestid.checkAgain));
    await waitFor(() => {
      expect(screen.getByTestId(activateTestid.checkResult)).toHaveAttribute("data-result", "failed");
    });

    vi.mocked(getMe).mockResolvedValue(PENDING);
    fireEvent.click(screen.getByTestId(activateTestid.checkAgain));
    await waitFor(() => {
      expect(turnstile.drawn).toHaveLength(1);
    });
    expect(screen.queryByTestId(activateTestid.unverified)).toBeNull();
  });

  it("R10423000 a refusal that says the email is not confirmed shows the same way on", async () => {
    providerStub();
    vi.mocked(activateAccount).mockRejectedValueOnce(refusal(403, "email_unverified", "Confirm your email address."));
    vi.mocked(getMe).mockResolvedValue(PENDING);
    await mount();
    await turnstile.pass();
    expect(await screen.findByTestId(activateTestid.unverified)).toBeInTheDocument();
    fireEvent.click(screen.getByTestId(activateTestid.checkAgain));
    await waitFor(() => {
      expect(turnstile.drawn).toHaveLength(2);
    });
  });

  it("R3147001 with no address it asks for one, sends it as an email change, and checks again", async () => {
    const sent = providerStub();
    const none = { ...PENDING, emailVerified: false, email: null };
    await mount(none);
    expect(screen.getByTestId(activateTestid.addEmail)).toHaveTextContent("This account has no email address yet.");
    expect(screen.queryByTestId(activateTestid.resend)).toBeNull();
    expect(screen.getByTestId(activateTestid.accountEmail)).toHaveTextContent("an account with no email address");
    expect(turnstile.drawn).toHaveLength(0);

    fireEvent.change(screen.getByTestId("settings-email-input"), { target: { value: " new@example.test " } });
    fireEvent.submit(screen.getByTestId("settings-email"));
    expect(await screen.findByTestId("settings-email-sent")).toHaveTextContent(
      "We emailed a confirmation link to new@example.test. Open it, then press Check again here.",
    );
    const change = sent.find(({ path, method }) => path === "/auth/v1/user" && method === "PUT");
    expect(change?.body).toMatchObject({ email: "new@example.test" });
    expect(change?.auth).toBe(`Bearer ${TOKEN}`);
    expect(change?.search.get("redirect_to")).toBe(`${window.location.origin}/login`);

    vi.mocked(getMe).mockResolvedValue({ ...PENDING, email: "new@example.test" });
    fireEvent.click(screen.getByTestId(activateTestid.checkAgain));
    await waitFor(() => {
      expect(screen.queryByTestId(activateTestid.unverified)).toBeNull();
    });
  });

  it("R3147001 with an address it is asked to confirm it", async () => {
    providerStub();
    await mount({ ...PENDING, emailVerified: false });
    expect(screen.queryByTestId(activateTestid.addEmail)).toBeNull();
    expect(screen.getByTestId(activateTestid.resend)).toBeInTheDocument();
  });
});

describe("R3147002 a new account's way back to an older one", () => {
  function tokenFor(provider: string): string {
    const part = (value: unknown): string =>
      btoa(JSON.stringify(value)).replace(/\+/g, "-").replace(/\//g, "_").replace(/(?:==?)?$/, "");
    return `${part({ alg: "none" })}.${part({ sub: "user-1", app_metadata: { provider } })}.sig`;
  }

  it.each([
    ["a pending Roblox sign-up", "custom:roblox", PENDING, true],
    ["a pending email sign-up", "email", PENDING, false],
    ["an active account", "custom:roblox", ACTIVE, false],
  ] as const)("R3147002 %s: offered %s", async (_who, provider, me, offered) => {
    vi.stubEnv("VITE_SUPABASE_URL", "https://project.supabase.co");
    vi.stubEnv("VITE_SUPABASE_PUBLISHABLE_KEY", "sb_publishable_test");
    vi.stubEnv("VITE_AUTH_OAUTH_PROVIDERS", "google,custom:roblox");
    await mount(me, tokenFor(provider));
    expect(screen.queryByTestId("move-to-existing") !== null).toBe(offered);
  });
});

describe("R9596000 the screen's sentences in two pieces", () => {
  it("R9596000 the way to play meanwhile, and an account with no address, read in one language", async () => {
    const account = { token: TOKEN, me: { ...PENDING, email: null } };
    const { rerender } = await mount(account.me);
    const drawn = (read: () => string | null | undefined) => () => {
      rerender(<ActivateRoute account={account} />);
      return read() ?? null;
    };
    expectOneLanguage(
      {
        "You can {play} in the meantime: it needs no account.": "Mientras tanto, {play}: no hace falta cuenta.",
        "play against the AI": "juega contra la IA",
      },
      drawn(() => screen.getByTestId(activateTestid.practice).textContent),
    );
    expectOneLanguage(
      { "Signed in as": "Sesión iniciada con", "an account with no email address": "una cuenta sin correo" },
      drawn(() => screen.getByTestId(activateTestid.accountEmail).parentElement?.textContent),
    );
  });
});
