// A visitor with no account on a private lobby's link and in the game it starts (R10420000 to R10420003), through the
// real modules over a stubbed `fetch`. The server decides who may play as a guest (CLAUDE.md rule 7).

import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { DEVICE_KEY_PREFIX, MIN_ACCOUNT_AGE_YEARS, TERMS_VERSION } from "@jackioh/server-config";
import { bgTestid } from "../battlegrounds/testids.ts";
import { loadFailedTestid } from "../failed/LoadFailed.tsx";
import { lobbyTestid } from "../lobby/testids.ts";
import { noteBattlegroundsOpen } from "../net/battlegroundsOpen.ts";
import { GUEST_STORAGE_KEY, forgetGuest, keepGuest, readGuest } from "../net/guest.ts";
import { announceAccountChange } from "../net/gate.ts";
import { BATTLEGROUNDS_LINK_STORAGE_KEY, ROOM_LINK_STORAGE_KEY } from "../net/roomLink.ts";
import { clearSession, writeSession } from "../net/session.ts";
import { at, refusal, stubServer, type Call, type Handler, type Reply, type StubServer } from "../test/stubServer.ts";
import { GOOD_TOKEN, SITE_KEY, stubTurnstile, type TurnstileStub } from "../test/turnstile.ts";
import { refuseSignUpHere, signUpRefusedHere, utcToday } from "./consent.ts";
import { consentTestid, guestTestid, loginTestid } from "./testids.ts";
import { TURNSTILE_SCRIPT_URL } from "./turnstile.ts";

const { App } = await import("../main.tsx");

const SLOW = { timeout: 5_000 } as const;
const CODE = "K7Q2XM";
const LINK = `/lobby/${CODE}`;
const KEY = `${DEVICE_KEY_PREFIX}first`;
const NEXT_KEY = `${DEVICE_KEY_PREFIX}second`;
const OLD_TERMS = "2020-01-01/2020-01-01";
const OLD_ENOUGH = utcToday().year - MIN_ACCOUNT_AGE_YEARS - 1;

const ME = {
  profile: { id: "p-guest", status: "pending" },
  deviceAccount: true,
  needsInviteCode: false,
  emailVerified: false,
  currentMatchId: null,
  email: null,
};

const LOBBY = {
  kind: "lobby",
  code: CODE,
  settings: { format: "duel", mode: "bo1" },
  expiresAt: Date.now() + 900_000,
  you: null,
  yourPick: null,
  seats: [
    { role: "host", player: { profileId: "p-ana", username: "Ana#1", status: "online" }, state: "choosing", deck: null, random: false },
    { role: "guest", player: null, state: "choosing", deck: null, random: false },
  ],
  startedAt: null,
  matchId: null,
  seriesId: null,
};

/** A server with guest play on, whose device keys are `keys`; `special` answers first. */
function serve(keys: Set<string>, special?: Handler): StubServer {
  return stubServer((call): Reply | Promise<Reply> | undefined => {
    const answer = special?.(call);
    if (answer !== undefined) return answer;
    const { method, path } = call;
    if (path === "/api/device-accounts" && method === "GET") return { status: 200, body: { open: true, siteKey: SITE_KEY } };
    if (path === "/api/device-accounts") {
      keys.add(NEXT_KEY);
      return { status: 201, body: { key: NEXT_KEY, username: "Guest#7" } };
    }
    const [scheme, key = ""] = (call.headers.authorization ?? "").split(" ");
    if (scheme !== "Device" || !keys.has(key)) return refusal(401, "unauthorized", "this device key is not valid");
    if (path === "/api/auth/me") return { status: 200, body: ME };
    if (path === `/api/lobbies/${CODE}`) return { status: 200, body: LOBBY };
    return refusal(403, "device_forbidden", "this needs an account; sign up to use it");
  });
}

function made(server: StubServer): Call[] {
  return server.to("POST", "/api/device-accounts");
}

async function openLink(): Promise<void> {
  at(LINK);
  render(<App />);
  await screen.findByTestId(guestTestid.screen, undefined, SLOW);
}

function answer(year: number = OLD_ENOUGH): void {
  fireEvent.change(screen.getByTestId(consentTestid.birthMonth), { target: { value: "1" } });
  fireEvent.change(screen.getByTestId(consentTestid.birthYear), { target: { value: String(year) } });
  fireEvent.click(screen.getByTestId(consentTestid.agree));
}

function play(): void {
  fireEvent.click(screen.getByTestId(guestTestid.submit));
}

let check: TurnstileStub;

beforeEach(() => {
  window.localStorage.clear();
  window.sessionStorage.clear();
  check = stubTurnstile();
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  window.localStorage.clear();
  window.sessionStorage.clear();
});

describe("R10420000 a lobby's link opened with no account", () => {
  it("R10420000 asks once, then opens the lobby as the device's own guest, and a second visit asks nothing", async () => {
    const server = serve(new Set());
    await openLink();
    await check.pass();
    answer();
    play();

    expect(await screen.findByTestId(lobbyTestid.screen, undefined, SLOW)).toBeInTheDocument();
    expect(await screen.findByTestId(lobbyTestid.enter, undefined, SLOW)).toBeEnabled();
    expect(made(server).map((call) => call.body)).toEqual([
      { termsVersion: TERMS_VERSION, birthYear: OLD_ENOUGH, birthMonth: 1, turnstileToken: GOOD_TOKEN },
    ]);
    expect(readGuest()).toEqual({ key: NEXT_KEY, termsVersion: TERMS_VERSION });
    // The link is spent, or Leave would land on the sign-in it waits behind.
    expect(window.sessionStorage.getItem(ROOM_LINK_STORAGE_KEY)).toBeNull();

    cleanup();
    at(LINK);
    render(<App />);
    expect(await screen.findByTestId(lobbyTestid.enter, undefined, SLOW)).toBeEnabled();
    expect(made(server)).toHaveLength(1);
    expect(server.calls.filter((call) => (call.headers.authorization ?? "").startsWith("Bearer"))).toEqual([]);
  });

  it("R10421004 a Battlegrounds lobby's link is a guest's too, and is spent once the guest is in", async () => {
    const view = { code: CODE, link: `/battlegrounds/lobby/${CODE}`, seats: [{ profileId: "p-ana", username: "Ana#1", ready: false }, { ready: false }], pace: "normal", host: 0, you: null, started: false, gameId: null, expiresAt: Date.now() + 900_000 };
    serve(new Set(), ({ path }) => {
      if (path === "/api/battlegrounds/constants") return { status: 200, body: { open: true } };
      return path === `/api/battlegrounds/lobbies/${CODE}` ? { status: 200, body: view } : undefined;
    });
    at(view.link);
    render(<App />);
    await screen.findByTestId(guestTestid.screen, undefined, SLOW);
    expect(window.sessionStorage.getItem(BATTLEGROUNDS_LINK_STORAGE_KEY)).toBe(CODE);
    await check.pass();
    answer();
    play();
    expect(await screen.findByTestId(bgTestid.lobbyJoin, undefined, SLOW)).toBeEnabled();
    expect(window.sessionStorage.getItem(BATTLEGROUNDS_LINK_STORAGE_KEY)).toBeNull();
    noteBattlegroundsOpen(null);
  });

  it("R10420000 goes to sign in, as before, while guest play is off, and keeps a key it may need again", async () => {
    keepGuest(KEY);
    serve(new Set(), ({ path }) => (path === "/api/device-accounts" ? refusal(404, "not_found", "no such endpoint") : undefined));
    at(LINK);
    render(<App />);
    expect(await screen.findByTestId(loginTestid.email, undefined, SLOW)).toBeInTheDocument();
    expect(window.location.pathname).toBe("/login");
    expect(window.sessionStorage.getItem(ROOM_LINK_STORAGE_KEY), "the link waits through the sign-in").toContain(CODE);
    expect(readGuest()?.key).toBe(KEY);
    expect(check.drawn).toHaveLength(0);
  });

  it("R10420000 asks again when the terms change, or the account is gone", async () => {
    window.localStorage.setItem(GUEST_STORAGE_KEY, JSON.stringify({ key: KEY, termsVersion: OLD_TERMS }));
    const keys = new Set([KEY]);
    const server = serve(keys);
    await openLink();
    cleanup();

    keepGuest(KEY);
    keys.delete(KEY);
    await openLink();
    expect(server.to("GET", "/api/auth/me")).toHaveLength(1);
    expect(readGuest(), "a key that names nobody is dropped").toBeNull();
  });

  it("R10420000 new terms leave a guest's key in place until the visitor agrees, so a game under way still resumes", async () => {
    window.localStorage.setItem(GUEST_STORAGE_KEY, JSON.stringify({ key: KEY, termsVersion: OLD_TERMS }));
    const server = serve(new Set([KEY]));
    await openLink();
    expect(readGuest()).toEqual({ key: KEY, termsVersion: OLD_TERMS });
    cleanup();

    at("/match/m-1");
    render(<App />);
    await waitFor(() => {
      expect(server.to("GET", "/api/auth/me").map((call) => call.headers.authorization)).toContain(`Device ${KEY}`);
    }, SLOW);
    expect(window.location.pathname, "no sign-in: the game's tab plays on").toBe("/match/m-1");
    cleanup();

    await openLink();
    await check.pass();
    answer();
    play();
    expect(await screen.findByTestId(lobbyTestid.enter, undefined, SLOW)).toBeEnabled();
    expect(readGuest(), "the agreement makes the next guest").toEqual({ key: NEXT_KEY, termsVersion: TERMS_VERSION });
  });

  it("R10420000 a guest another tab makes while this one asks the server is kept, and plays here too", async () => {
    let tell = (): void => undefined;
    const told = new Promise<Reply>((resolve) => {
      tell = () => {
        resolve({ status: 200, body: { open: true, siteKey: SITE_KEY } });
      };
    });
    const server = serve(new Set([KEY]), ({ method, path }) => (method === "GET" && path === "/api/device-accounts" ? told : undefined));
    at(LINK);
    render(<App />);
    await waitFor(() => {
      expect(server.to("GET", "/api/device-accounts")).not.toHaveLength(0);
    }, SLOW);
    window.localStorage.setItem(GUEST_STORAGE_KEY, JSON.stringify({ key: KEY, termsVersion: TERMS_VERSION }));
    tell();
    expect(await screen.findByTestId(lobbyTestid.enter, undefined, SLOW)).toBeEnabled();
    expect(readGuest()?.key).toBe(KEY);
    expect(made(server)).toHaveLength(0);
  });

  it("R10420000 Play after another tab has made the guest plays as that guest and makes no second one", async () => {
    const server = serve(new Set([KEY]));
    await openLink();
    await check.pass();
    answer();
    window.localStorage.setItem(GUEST_STORAGE_KEY, JSON.stringify({ key: KEY, termsVersion: TERMS_VERSION }));
    play();
    expect(await screen.findByTestId(lobbyTestid.enter, undefined, SLOW)).toBeEnabled();
    expect(readGuest()?.key).toBe(KEY);
    expect(made(server)).toHaveLength(0);
  });

  it("R10420000 a guest the browser will not store plays in this page alone", async () => {
    const server = serve(new Set());
    await openLink();
    await check.pass();
    answer();
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new DOMException("full", "QuotaExceededError");
    });
    play();
    expect(await screen.findByTestId(lobbyTestid.enter, undefined, SLOW)).toBeEnabled();
    vi.restoreAllMocks();
    expect(window.localStorage.getItem(GUEST_STORAGE_KEY)).toBeNull();
    expect(readGuest()?.key).toBe(NEXT_KEY);
    expect(made(server)).toHaveLength(1);
    forgetGuest();
  });

  it("R10420000 asks again when the account goes while its lobby is open", async () => {
    keepGuest(KEY);
    const keys = new Set([KEY]);
    serve(keys);
    at(LINK);
    render(<App />);
    await screen.findByTestId(lobbyTestid.enter, undefined, SLOW);
    keys.delete(KEY);
    announceAccountChange();
    expect(await screen.findByTestId(guestTestid.screen, undefined, SLOW)).toBeInTheDocument();
  });

  it("R10420000 a guest who is in stays in when the server does not answer a later read", async () => {
    keepGuest(KEY);
    let down = false;
    const server = serve(new Set([KEY]), ({ path }) => (down && path === "/api/auth/me" ? refusal(500, "internal", "no") : undefined));
    at(LINK);
    render(<App />);
    await screen.findByTestId(lobbyTestid.enter, undefined, SLOW);
    down = true;
    const before = server.to("GET", "/api/auth/me").length;
    announceAccountChange();
    await waitFor(() => {
      expect(server.to("GET", "/api/auth/me").length).toBeGreaterThan(before);
    }, SLOW);
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(screen.getByTestId(lobbyTestid.enter)).toBeEnabled();
    expect(screen.queryByTestId(guestTestid.error)).toBeNull();
    expect(readGuest()?.key).toBe(KEY);
  });

  it("R10420000 a sign-in takes the device from its guest, and signing out does not bring it back", () => {
    keepGuest(KEY);
    writeSession({ accessToken: "tok" });
    expect(readGuest()).toBeNull();
    clearSession();
    expect(readGuest()).toBeNull();
  });

  it("R10420000 a game's address asks nobody: a device with no guest signs in", async () => {
    const server = serve(new Set());
    at("/match/m-1");
    render(<App />);
    expect(await screen.findByTestId(loginTestid.email, undefined, SLOW)).toBeInTheDocument();
    expect(server.to("GET", "/api/device-accounts")).toHaveLength(0);
  });
});

describe("R10420001 the one screen", () => {
  it("R10420001 names what is missing, and sends nothing until it is all there", async () => {
    const server = serve(new Set());
    await openLink();
    play();
    expect(screen.getByTestId(consentTestid.birthError)).toBeInTheDocument();
    expect(screen.getByTestId(consentTestid.agreeError)).toBeInTheDocument();
    expect(document.activeElement).toBe(screen.getByTestId(consentTestid.birthMonth));
    // #6959: a message goes as its field is answered.
    answer();
    expect(screen.queryByTestId(consentTestid.birthError)).toBeNull();
    expect(screen.queryByTestId(consentTestid.agreeError)).toBeNull();
    expect(made(server)).toHaveLength(0);
  });

  it("R10420001 pressing Play before the check has passed waits for it", async () => {
    const server = serve(new Set());
    await openLink();
    answer();
    play();
    expect(screen.getByTestId(guestTestid.submit)).toBeDisabled();
    expect(made(server)).toHaveLength(0);
    await check.pass();
    expect(await screen.findByTestId(lobbyTestid.screen, undefined, SLOW)).toBeInTheDocument();
    expect(made(server)).toHaveLength(1);
  });

  it("R10420001 an answer under the minimum age is sign-up's refusal, and locks both on this device", async () => {
    const server = serve(new Set());
    await openLink();
    await check.pass();
    answer(utcToday().year - 1);
    play();
    const refused = await screen.findByTestId(consentTestid.refused, undefined, SLOW);
    expect(refused).toHaveTextContent("We can't create an account for you.");
    expect(refused).not.toHaveTextContent(/\d|\bage\b|young|old/i);
    expect(signUpRefusedHere()).toBe(true);
    expect(made(server), "no birth date leaves the device").toHaveLength(0);
  });

  it("R10420001 the server's under_age is the same refusal", async () => {
    serve(new Set(), ({ method, path }) =>
      method === "POST" && path === "/api/device-accounts" ? refusal(403, "under_age", "We can't create an account for you.") : undefined,
    );
    await openLink();
    await check.pass();
    answer();
    play();
    expect(await screen.findByTestId(consentTestid.refused, undefined, SLOW)).toBeInTheDocument();
    expect(signUpRefusedHere()).toBe(true);
    expect(readGuest()).toBeNull();
  });

  it("R10420001 a device sign-up refused is refused here too, and runs no check", async () => {
    refuseSignUpHere();
    serve(new Set());
    await openLink();
    expect(screen.getByTestId(consentTestid.refused)).toBeInTheDocument();
    expect(screen.queryByTestId(guestTestid.submit)).toBeNull();
    expect(screen.getByTestId(guestTestid.signIn)).toBeInTheDocument();
    expect(check.drawn).toHaveLength(0);
  });
});

describe("R10420002 a check that does not pass", () => {
  function waysOut(): void {
    expect(screen.getByTestId(guestTestid.signIn)).toHaveAttribute("href", "/login");
    expect(screen.getByTestId(guestTestid.practice)).toHaveAttribute("href", "/practice");
  }

  it("R10420002 a check that fails says so, keeps the answers, and Try again draws a new one", async () => {
    const server = serve(new Set());
    await openLink();
    answer();
    await check.fail();
    expect(screen.getByTestId(guestTestid.error)).toHaveTextContent("The check didn't finish. Try again.");
    waysOut();
    expect(check.drawn).toHaveLength(1);
    fireEvent.click(screen.getByTestId(guestTestid.retry));
    await waitFor(() => {
      expect(check.drawn).toHaveLength(2);
    });
    await check.pass();
    play();
    expect(await screen.findByTestId(lobbyTestid.screen, undefined, SLOW)).toBeInTheDocument();
    expect(made(server)).toHaveLength(1);
  });

  it("R10420002 a script that does not load is a failed check", async () => {
    vi.unstubAllGlobals();
    serve(new Set());
    await openLink();
    // The screen stands a moment before its effect adds the script.
    const script = await waitFor(() => {
      const added = document.querySelector(`script[src="${TURNSTILE_SCRIPT_URL}"]`);
      expect(added).not.toBeNull();
      return added;
    }, SLOW);
    script?.dispatchEvent(new Event("error"));
    expect(await screen.findByTestId(guestTestid.error, undefined, SLOW)).toBeInTheDocument();
    waysOut();
  });

  it.each([
    ["refused by Cloudflare", refusal(403, "check_failed", "The check didn't pass. Try it again."), "The check didn't pass. Try it again."],
    ["not to be had", refusal(503, "unavailable", "Playing as a guest isn't available right now. Try again later."), "isn't available right now"],
    ["of terms that changed", refusal(409, "update_required", "the terms changed"), "Reload the page to read them."],
  ])("R10420002 an account %s is said, and the token is not sent twice", async (_what, reply, words) => {
    const server = serve(new Set(), ({ method, path }) => (method === "POST" && path === "/api/device-accounts" ? reply : undefined));
    await openLink();
    await check.pass();
    answer();
    play();
    expect(await screen.findByTestId(guestTestid.error, undefined, SLOW)).toHaveTextContent(words);
    expect(made(server)).toHaveLength(1);
    expect(screen.queryByTestId(guestTestid.submit), "Try again first: the token is spent").toBeNull();
    waysOut();
  });

  it("R10420002 a network that made too many waits as long as the server says", async () => {
    serve(new Set(), ({ method, path }) =>
      method === "POST" && path === "/api/device-accounts"
        ? { status: 429, body: { error: { code: "rate_limited", message: "too many", details: { retryAfterMs: 1_800_000 } } } }
        : undefined,
    );
    await openLink();
    await check.pass();
    answer();
    play();
    expect(await screen.findByTestId(guestTestid.error, undefined, SLOW)).toHaveTextContent("about 30 minutes");
    expect(screen.getByTestId(guestTestid.retry)).toBeDisabled();
  });

  it("R10420002 guest play on with no check to run says so, with the same ways on", async () => {
    let siteKey: string | null = null;
    serve(new Set(), ({ method, path }) =>
      method === "GET" && path === "/api/device-accounts" ? { status: 200, body: { open: siteKey !== null, siteKey } } : undefined,
    );
    at(LINK);
    render(<App />);
    const panel = await screen.findByTestId(guestTestid.unavailable, undefined, SLOW);
    expect(panel).toHaveTextContent("Playing as a guest isn't available right now.");
    waysOut();
    siteKey = SITE_KEY;
    fireEvent.click(within(panel).getByTestId(guestTestid.retry));
    expect(await screen.findByTestId(guestTestid.screen, undefined, SLOW)).toBeInTheDocument();
  });

  it("R10420002 a server that does not answer offers Try again and the same ways on", async () => {
    let down = true;
    serve(new Set(), ({ path }) => {
      if (down && path === "/api/device-accounts") throw new TypeError("Failed to fetch");
      return undefined;
    });
    at(LINK);
    render(<App />);
    expect(await screen.findByTestId(loadFailedTestid.reason, undefined, SLOW)).toHaveTextContent("Couldn't reach JackiOh");
    waysOut();
    down = false;
    fireEvent.click(screen.getByTestId(guestTestid.retry));
    expect(await screen.findByTestId(guestTestid.screen, undefined, SLOW)).toBeInTheDocument();
  });

  it("R10420002 no other screen loads Cloudflare's script", async () => {
    vi.unstubAllGlobals();
    serve(new Set());
    for (const path of ["/", "/play", "/login"]) {
      at(path);
      render(<App />);
      await waitFor(() => {
        expect(document.querySelector(".app-shell, main")).not.toBeNull();
      }, SLOW);
      cleanup();
    }
    expect(document.querySelector(`script[src="${TURNSTILE_SCRIPT_URL}"]`)).toBeNull();
  });
});
