// A site that signs in through the Jlore Studios login: `/login`, the account page, the activation screen and signing out
// (R10222005, R10222003, R10222004).

import { StrictMode, type ReactElement } from "react";

import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { challengeForRequest } from "../auth/pkce.ts";
import { adoptAuthRedirect, clearConsumedAuthRedirect } from "../auth/redirect.ts";
import { signOut } from "../auth/signOut.ts";
import { twoStepTestid } from "../auth/TwoStepSettings.tsx";
import { linkedTestid } from "../auth/LinkedAccounts.tsx";
import { activateTestid, loginTestid, sharedLoginTestid } from "../auth/testids.ts";
import JlorePill, { jlorePillTestid } from "../economy/JlorePill.tsx";
import type { MeResponse } from "../net/api.ts";
import { FLOW_STORAGE_KEY, SET_SESSION_HEADER } from "../net/amplifyAuth.ts";
import { announceAccountChange, useAccount } from "../net/gate.ts";
import { jloreLogin, jlorePage } from "../net/jlore.ts";
import { loginPath, paths } from "../net/navigate.ts";
import { clearSession, readSession, writeSession } from "../net/session.ts";
import { changeEmailTestid } from "../settings/ChangeEmail.tsx";
import AccountRoute, { accountTestid } from "./account.tsx";
import { accountSectionPath } from "./accountSections.ts";
import ActivateRoute from "./activate.tsx";
import SharedLoginRoute from "./shared-login.tsx";

const LOGIN = "https://account.jlore.test";
const AWAY = `${LOGIN}/api/auth/oauth2/authorize?client_id=jackioh`;
const TOKEN = "abc.sig";
const SESSION_COOKIE = `__Host-amplifygen3.session_token=${TOKEN}; Path=/`;
const STAND_IN = "abcdefghijklmnopqrstuvwx27@id.jlore.test";
const RETURN = "/?amplifygen3_mode=token&amplifygen3_resume=h1";

const ME: MeResponse = {
  profile: { id: "p1", status: "pending" },
  emailVerified: false,
  currentMatchId: null,
  email: null,
};

let answers: Record<string, { status?: number; body?: unknown; cookies?: string[] }> = {};
const asked: { path: string; body: unknown }[] = [];
const went: string[] = [];

const paged = (path: string): unknown => asked.find((call) => call.path === path)?.body;

async function show(path: string, screenOf: ReactElement = <SharedLoginRoute />): Promise<void> {
  window.history.replaceState(null, "", path);
  adoptAuthRedirect(paths.login);
  render(<StrictMode>{screenOf}</StrictMode>);
  await act(async () => Promise.resolve());
}

/** As the login leaves this browser for its pages: what Amplify gave it to come back with. */
async function left(): Promise<void> {
  await challengeForRequest("oauth");
  window.localStorage.setItem(FLOW_STORAGE_KEY, JSON.stringify({ state: "x.state=1" }));
  answers["/token-mode/resume"] = { body: { redirectTo: "/" }, cookies: [SESSION_COOKIE] };
  answers["/get-session"] = { body: { user: { id: "user-1", email: STAND_IN, name: "Max", emailVerified: true } } };
}

const step = (): string | undefined => screen.getByTestId(sharedLoginTestid.screen).dataset["step"];

beforeEach(() => {
  asked.length = 0;
  went.length = 0;
  answers = {
    "/api/auth/second-factor": { body: { on: false, proved: false } },
    "/sign-in/social": { body: { url: AWAY }, cookies: ["x.state=1; Path=/"] },
    "/sign-out": {},
  };
  vi.stubEnv("VITE_AMPLIFY_BACKEND_URL", "https://app.backend.amplify.test");
  vi.stubEnv("VITE_AMPLIFY_BACKEND_PUBLISHABLE_KEY", "key");
  vi.stubEnv("VITE_AUTH_OAUTH_PROVIDERS", "google,custom:roblox");
  vi.stubEnv("VITE_JLORE_LOGIN_URL", LOGIN);
  vi.stubEnv("VITE_JLORE_ID_DOMAIN", "id.jlore.test");
  vi.stubGlobal("fetch", async (input: string | URL, init?: RequestInit) => {
    const path = new URL(String(input), window.location.origin).pathname.replace(/^\/auth\//u, "/");
    asked.push({ path, body: typeof init?.body === "string" ? JSON.parse(init.body) : null });
    const { status = 200, body = {}, cookies } = answers[path] ?? { status: 404 };
    const headers = new Headers(cookies === undefined ? {} : { [SET_SESSION_HEADER]: JSON.stringify(cookies) });
    return Promise.resolve(new Response(JSON.stringify(body), { status, headers }));
  });
  const leave = (to: string | URL): void => {
    went.push(String(to));
  };
  const real = window.location;
  vi.stubGlobal(
    "location",
    new Proxy({} as Location, {
      get: (_, name) => (name === "assign" || name === "replace" ? leave : (Reflect.get(real, name) as unknown)),
    }),
  );
});

afterEach(() => {
  cleanup();
  clearConsumedAuthRedirect();
  clearSession();
  window.localStorage.clear();
  window.sessionStorage.clear();
  window.history.replaceState(null, "", "/");
  vi.unstubAllEnvs();
  vi.unstubAllGlobals();
});

describe("the setting", () => {
  it("R10222005 counts only as a whole https address, on a site that signs in with Amplify", () => {
    expect(jloreLogin()).toBe(LOGIN);
    expect(jlorePage("account")).toBe(`${LOGIN}/account?site=jackioh`);
    for (const wrong of ["", "account.jlore.test", "http://account.jlore.test", `${LOGIN}/`, `${LOGIN}/a`]) {
      vi.stubEnv("VITE_JLORE_LOGIN_URL", wrong);
      expect(jloreLogin(), wrong).toBeNull();
      expect(jlorePage("sign-out"), wrong).toBeNull();
    }
    vi.stubEnv("VITE_JLORE_LOGIN_URL", LOGIN);
    vi.stubEnv("VITE_AMPLIFY_BACKEND_URL", "");
    expect(jloreLogin()).toBeNull();
  });
});

describe("signing in", () => {
  it("R10222005 opens the login by itself, once, and waits for a press from somebody who came straight back", async () => {
    await show(paths.login);
    await waitFor(() => {
      expect(went).toEqual([AWAY]);
    });
    expect(paged("/sign-in/social")).toMatchObject({ provider: "jlore" });
    cleanup();

    await show(paths.login);
    expect(step()).toBe("ask");
    expect(went).toEqual([AWAY]);
    const press = screen.getByTestId(sharedLoginTestid.signIn);
    expect([...(press.parentElement?.children ?? [])].map(({ textContent }) => textContent)).toEqual([
      "You'll be redirected to the Jlore Studios accounts portal.",
      "Continue",
    ]);
    fireEvent.click(press);
    await waitFor(() => {
      expect(went).toEqual([AWAY, AWAY]);
    });
  });

  it("R10222005 says so when the login can't be opened, and offers it again", async () => {
    answers["/sign-in/social"] = { status: 502 };
    await show(paths.login);
    await waitFor(() => {
      expect(step()).toBe("ask");
    });
    expect(screen.getByTestId(sharedLoginTestid.error).textContent).toContain("Try again");
    expect(went).toEqual([]);
  });

  it("R10222005 tells a player whose session ended before it sends them away", async () => {
    await show(loginPath({ reason: "expired" }));
    expect(step()).toBe("ask");
    expect(screen.getByTestId(sharedLoginTestid.notice)).toBeDefined();
    expect(went).toEqual([]);
  });

  it("R10222005 sends a player who is signed in to the menu", async () => {
    writeSession({ accessToken: TOKEN });
    await show(paths.login);
    expect(window.location.pathname).toBe(paths.landing);
    expect(went).toEqual([]);
  });

  it("R10222008 a tab open while the login signed its player out everywhere can sign in again, and shows no coins", async () => {
    // Amplify still has the session, and the server takes it until the login's word comes in.
    answers["/get-session"] = { body: { user: { id: "user-1", email: STAND_IN, name: "Max", emailVerified: true } } };
    answers["/api/auth/me"] = { body: { ...ME, profile: { id: "p1", status: "active" } } };
    answers["/api/wallet"] = { body: { jlore: 100 } };
    writeSession({ accessToken: TOKEN, refreshToken: TOKEN });
    function Menu(): ReactElement {
      const account = useAccount();
      return (
        <p data-testid="menu" data-account={account.kind}>
          <JlorePill />
        </p>
      );
    }
    await show(paths.landing, <Menu />);
    await screen.findByTestId(jlorePillTestid);

    answers["/api/auth/me"] = { status: 401 };
    act(announceAccountChange);
    await waitFor(() => {
      expect(screen.getByTestId("menu").dataset["account"]).toBe("anonymous");
    });
    expect(screen.queryByTestId(jlorePillTestid)).toBeNull();
    expect(asked.map(({ path }) => path)).toContain("/sign-out");
    cleanup();

    await show(paths.login);
    await waitFor(() => {
      expect(went).toEqual([AWAY]);
    });
  });

  it("R10222001 comes back signed in, with the stand-in address read as none", async () => {
    await left();
    await show(RETURN);
    await waitFor(() => {
      expect(readSession()?.accessToken).toBe(TOKEN);
    });
    expect(readSession()?.account?.email).toBeNull();
    expect(window.location.pathname).toBe(paths.landing);
    expect(asked.filter(({ path }) => path === "/token-mode/resume")).toHaveLength(1);
  });

  it("R10222005 signs nobody in on a return this browser did not leave for, or one that was refused", async () => {
    await show(RETURN);
    await waitFor(() => {
      expect(step()).toBe("ask");
    });
    expect(screen.getByTestId(sharedLoginTestid.error)).toBeDefined();
    cleanup();
    clearConsumedAuthRedirect();

    await challengeForRequest("oauth");
    await show("/?amplifygen3_mode=token&amplifygen3_resume=&error=access_denied");
    expect(step()).toBe("ask");
    expect(readSession()).toBeNull();
    expect(asked).toEqual([]);
    expect(went).toEqual([]);
  });

  it("R9324001 still asks for the code of an app added in JackiOh, and ends the session of a player who cancels", async () => {
    await left();
    answers["/api/auth/second-factor"] = { body: { on: true, proved: false } };
    await show(RETURN);
    await waitFor(() => {
      expect(step()).toBe("code");
    });
    expect(readSession()).toBeNull();
    answers["/api/auth/second-factor/prove"] = { status: 400, body: { error: { code: "invalid_code", message: "no" } } };
    const typeCode = (): void => {
      fireEvent.change(screen.getByTestId(loginTestid.code), { target: { value: "123456" } });
      fireEvent.click(screen.getByTestId(loginTestid.submit));
    };
    typeCode();
    await waitFor(() => {
      expect(screen.getByTestId(sharedLoginTestid.error)).toBeDefined();
    });
    expect(readSession()).toBeNull();
    answers["/api/auth/second-factor/prove"] = {};
    typeCode();
    await waitFor(() => {
      expect(readSession()?.accessToken).toBe(TOKEN);
    });
    cleanup();
    clearSession();
    clearConsumedAuthRedirect();

    await left();
    await show(RETURN);
    await waitFor(() => {
      expect(step()).toBe("code");
    });
    fireEvent.click(screen.getByTestId(loginTestid.mfaCancel));
    await waitFor(() => {
      expect(asked.some(({ path }) => path === "/sign-out")).toBe(true);
    });
    expect(step()).toBe("ask");
    expect(readSession()).toBeNull();
  });
});

describe("the rest of the site", () => {
  it("R10222005 signing out here goes on to the login, which may still know this browser", () => {
    writeSession({ accessToken: TOKEN, expiresAt: Date.now() + 80_000_000 });
    signOut();
    expect(readSession()).toBeNull();
    expect(went).toEqual([`${LOGIN}/sign-out?site=jackioh`]);
  });

  it("R10222005 the account page leaves the email, password and links to the login, and an app added here can only go", async () => {
    writeSession({ accessToken: TOKEN });
    const account = <AccountRoute token={TOKEN} me={ME} />;
    await show(accountSectionPath("security"), account);
    expect(screen.getByTestId(accountTestid.jlore).getAttribute("href")).toBe(`${LOGIN}/account?site=jackioh`);
    for (const gone of [changeEmailTestid.root, accountTestid.changePassword, linkedTestid.section, twoStepTestid.section]) {
      expect(screen.queryByTestId(gone), gone).toBeNull();
    }
    cleanup();

    answers["/api/auth/second-factor"] = { body: { on: true, proved: true } };
    await show(accountSectionPath("security"), account);
    await waitFor(() => {
      expect(screen.getByTestId(twoStepTestid.state).dataset["state"]).toBe("on");
    });
    fireEvent.click(screen.getByTestId(twoStepTestid.remove));
    fireEvent.click(screen.getByTestId(twoStepTestid.removeConfirm));
    await waitFor(() => {
      expect(screen.getByTestId(twoStepTestid.notice)).toBeDefined();
    });
    expect(screen.queryByTestId(twoStepTestid.start)).toBeNull();
  });

  it("R10222004 deleting the account here says that the Jlore Studios account stays", async () => {
    writeSession({ accessToken: TOKEN });
    await show(accountSectionPath("delete"), <AccountRoute token={TOKEN} me={ME} />);
    fireEvent.click(screen.getByTestId(accountTestid.deleteStart));
    expect(screen.getByTestId(accountTestid.deleteKeeps)).toBeDefined();
  });

  it("R10222003 the activation screen sends a player with no address to the login, and has the server look again", async () => {
    writeSession({ accessToken: TOKEN });
    answers["/api/account/activation"] = { body: { siteKey: null, paused: false } };
    answers["/api/jlore/address"] = { body: { emailVerified: false } };
    await show(paths.activate, <ActivateRoute account={{ token: TOKEN, me: ME }} />);
    expect(screen.getByTestId(activateTestid.jlore).getAttribute("href")).toBe(`${LOGIN}/account?site=jackioh`);
    expect(screen.queryByTestId(changeEmailTestid.root)).toBeNull();
    fireEvent.click(screen.getByTestId(activateTestid.checkAgain));
    await waitFor(() => {
      expect(screen.getByTestId(activateTestid.checkResult).dataset["result"]).toBe("unchanged");
    });
    answers["/api/jlore/address"] = { body: { emailVerified: true } };
    fireEvent.click(screen.getByTestId(activateTestid.checkAgain));
    await waitFor(() => {
      expect(screen.queryByTestId(activateTestid.unverified)).toBeNull();
    });
  });
});
