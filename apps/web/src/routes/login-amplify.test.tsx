// `/login`, `/reset-password` and `/account`'s linking on a build that signs in with Amplify (R9324005, R9324006).

import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { AUTH_PASSWORD_MIN_LENGTH } from "@jackioh/server-config";
import LinkedAccounts, { linkedTestid } from "../auth/LinkedAccounts.tsx";
import { challengeForRequest } from "../auth/pkce.ts";
import {
  adoptAuthRedirect,
  clearConsumedAuthRedirect,
  recoverySession,
  releaseRecoverySession,
  takeLinkResult,
} from "../auth/redirect.ts";
import { loginTestid, resetTestid } from "../auth/testids.ts";
import { FLOW_STORAGE_KEY, SET_SESSION_HEADER } from "../net/amplifyAuth.ts";
import { AUTH_MESSAGES, AUTH_NOTICES } from "../net/auth.ts";
import { paths } from "../net/navigate.ts";
import { clearSession, readSession, writeSession } from "../net/session.ts";
import LoginRoute from "./login.tsx";
import ResetPasswordRoute from "./reset-password.tsx";

const BACKEND = "https://app.backend.amplify.test";
const TOKEN = "abc.sig";
const USER = { id: "user-1", email: "a@example.test", name: "Player", emailVerified: true };
const PASSWORD = "x".repeat(AUTH_PASSWORD_MIN_LENGTH);

let answers: Record<string, { status?: number; body?: unknown; cookies?: string[] }> = {};
const asked: string[] = [];

/** Opens `path` as a link does: read and scrubbed at boot, then `/login`. */
async function follow(path: string): Promise<void> {
  window.history.replaceState(null, "", path);
  adoptAuthRedirect(paths.login);
  render(<LoginRoute />);
  await act(async () => Promise.resolve());
}

beforeEach(() => {
  asked.length = 0;
  answers = { "/api/auth/second-factor": { body: { on: false, proved: false } } };
  vi.stubEnv("VITE_AMPLIFY_BACKEND_URL", BACKEND);
  vi.stubEnv("VITE_AMPLIFY_BACKEND_PUBLISHABLE_KEY", "key");
  vi.stubEnv("VITE_AUTH_OAUTH_PROVIDERS", "google,custom:roblox");
  vi.stubEnv("VITE_GOOGLE_CLIENT_ID", "");
  vi.stubGlobal("fetch", async (input: string | URL) => {
    const path = new URL(String(input), window.location.origin).pathname.replace(/^\/auth\//u, "/");
    asked.push(path);
    const { status = 200, body = {}, cookies } = answers[path] ?? { status: 404 };
    const headers = new Headers(cookies === undefined ? {} : { [SET_SESSION_HEADER]: JSON.stringify(cookies) });
    return Promise.resolve(new Response(JSON.stringify(body), { status, headers }));
  });
});

afterEach(() => {
  cleanup();
  clearConsumedAuthRedirect();
  releaseRecoverySession();
  clearSession();
  window.localStorage.clear();
  window.sessionStorage.clear();
  window.history.replaceState(null, "", "/");
  vi.unstubAllEnvs();
  vi.unstubAllGlobals();
});

describe("a mailed link's return", () => {
  it("R9324005 says the address is confirmed, signs nobody in and asks no one anything", async () => {
    await follow("/login?confirmed=signup");
    expect(screen.getByTestId(loginTestid.confirmed).textContent).toBe(AUTH_NOTICES.emailConfirmed);
    expect(window.location.search).toBe("");
    expect(readSession()).toBeNull();
    expect(asked).toEqual([]);
  });

  it("R9324005 says a changed address is confirmed", async () => {
    await follow("/login?confirmed=email_change");
    expect(screen.getByTestId(loginTestid.emailChanged).textContent).toBe(AUTH_NOTICES.emailChanged);
  });

  it("R9324005 a spent link reads as one, whatever sign-in this browser last started", async () => {
    await challengeForRequest("oauth");
    await follow("/login?reset=1&error=INVALID_TOKEN");
    expect(screen.getByTestId(loginTestid.linkError).textContent).toBe(AUTH_MESSAGES.linkExpired);
    expect(screen.queryByTestId(loginTestid.oauthError)).toBeNull();
  });

  it("R9324005 a reset link saves a password, then asks for a sign-in with it", async () => {
    await follow("/login?reset=1&token=t0k");
    expect(window.location.pathname).toBe(paths.resetPassword);
    expect(recoverySession()?.email).toBeNull();
    cleanup();

    answers["/reset-password"] = { body: { status: true } };
    render(<ResetPasswordRoute />);
    fireEvent.change(screen.getByTestId(resetTestid.password), { target: { value: PASSWORD } });
    fireEvent.change(screen.getByTestId(resetTestid.confirm), { target: { value: PASSWORD } });
    fireEvent.submit(screen.getByTestId(resetTestid.form));
    await waitFor(() => {
      expect(window.location.pathname).toBe(paths.login);
    });
    expect(asked).toEqual(["/reset-password"]);
    expect(readSession()).toBeNull();
    expect(recoverySession()).toBeNull();
    cleanup();

    render(<LoginRoute />);
    expect(screen.getByTestId(loginTestid.passwordSaved).textContent).toBe(AUTH_NOTICES.passwordSaved);
  });
});

describe("a provider's return", () => {
  async function left(flow: "oauth" | "link"): Promise<void> {
    await challengeForRequest(flow);
    window.localStorage.setItem(FLOW_STORAGE_KEY, JSON.stringify({ state: "x.state=1" }));
  }

  it("R9324005 signs in the browser that left for it", async () => {
    await left("oauth");
    answers["/token-mode/resume"] = { body: { redirectTo: "/" }, cookies: [`__Host-amplifygen3.session_token=${TOKEN}; Path=/`] };
    answers["/get-session"] = { body: { user: USER } };
    await follow("/?amplifygen3_mode=token&amplifygen3_resume=h1");
    await waitFor(() => {
      expect(readSession()?.accessToken).toBe(TOKEN);
    });
    expect(window.location.pathname).toBe(paths.landing);
  });

  it("R9324005 in any other browser signs nobody in, and says the sign-in didn't finish", async () => {
    await follow("/?amplifygen3_mode=token&amplifygen3_resume=h1");
    await waitFor(() => {
      expect(screen.getByTestId(loginTestid.oauthError).textContent).toBe(AUTH_MESSAGES.oauthFailed);
    });
    expect(screen.queryByTestId(loginTestid.linkError)).toBeNull();
    expect(readSession()).toBeNull();
    expect(asked).toEqual([]);
  });

  it("R9324005 a refused link goes back to the account page, still signed in", async () => {
    writeSession({ accessToken: TOKEN });
    await left("link");
    answers["/token-mode/resume"] = { body: { redirectTo: "/?error=account_already_linked_to_different_user" } };
    await follow("/?amplifygen3_mode=token&amplifygen3_resume=h1");
    await waitFor(() => {
      expect(window.location.pathname).toBe(paths.account);
    });
    expect(takeLinkResult()).toBe("failed");
    expect(readSession()?.accessToken).toBe(TOKEN);
  });
});

describe("linking Roblox", () => {
  it("R9324006 is offered neither on the sign-in page nor on the account page, and an account that has it says so", async () => {
    await follow("/login");
    expect(screen.queryByTestId(loginTestid.robloxHint)).toBeNull();
    cleanup();

    const providersShown = async (identities: unknown[]): Promise<(string | null)[]> => {
      answers["/list-accounts"] = { body: identities };
      render(<LinkedAccounts token={TOKEN} />);
      const rows = await screen.findAllByTestId(linkedTestid.row);
      const shown = rows.map((element) => element.getAttribute("data-provider"));
      cleanup();
      return shown;
    };
    expect(await providersShown([{ id: "i1", providerId: "credential" }])).toEqual(["google"]);
    expect(await providersShown([{ id: "i2", providerId: "roblox" }])).toEqual(["google", "custom:roblox"]);
  });
});
