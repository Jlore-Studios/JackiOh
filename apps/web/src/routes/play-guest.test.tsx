// The Play page and the title screen for a visitor with no account while guest play is on, and Casual for a person with
// one (R10420004, R10420005), through the real modules over a stubbed `fetch`. The one screen itself is
// `auth/GuestGate.test.tsx`'s.

import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { DEVICE_KEY_PREFIX, MIN_ACCOUNT_AGE_YEARS, READY_DECKS } from "@jackioh/server-config";
import { utcToday } from "../auth/consent.ts";
import { consentTestid, guestTestid, landingTestid, loginTestid } from "../auth/testids.ts";
import { lobbyTestid } from "../lobby/testids.ts";
import { CASUAL_GAMES_KEY } from "../net/casualGame.ts";
import { keepGuest } from "../net/guest.ts";
import { noteGuestPlay } from "../net/guestPlay.ts";
import { noteJlardsOpen } from "../net/jlardsOpen.ts";
import { forgetQueued } from "../net/liveGame.ts";
import { E2E_SESSION_STORAGE_KEY } from "../net/session.ts";
import { menuShellTestid } from "../shell/testids.ts";
import { at, refusal, stubServer, type Handler, type Reply, type StubServer } from "../test/stubServer.ts";
import { SITE_KEY, stubTurnstile, type TurnstileStub } from "../test/turnstile.ts";
import { playGroupTestid, playTestid } from "./playTestids.ts";

const { App } = await import("../main.tsx");

const SLOW = { timeout: 5_000 } as const;
const KEY = `${DEVICE_KEY_PREFIX}first`;

/** A server whose guest play is `open`: it knows one device key, a person's token, and an open Casual queue. */
function serve({ open = true, jlards = false, special }: { open?: boolean; jlards?: boolean; special?: Handler } = {}): StubServer {
  const me = (guest: boolean): Reply => ({
    status: 200,
    body: {
      profile: { id: guest ? "p-guest" : "p-ada", status: guest ? "pending" : "active" },
      ...(guest ? { deviceAccount: true } : {}),
      needsInviteCode: false,
      emailVerified: !guest,
      currentMatchId: null,
      email: null,
      guestPlay: open,
      ...(jlards ? { jlardsOpen: true } : {}),
    },
  });
  return stubServer((call): Reply | Promise<Reply> | undefined => {
    const answer = special?.(call);
    if (answer !== undefined) return answer;
    const { method, path } = call;
    if (path === "/api/device-accounts") {
      if (!open) return refusal(404, "not_found", "no such endpoint");
      return method === "GET" ? { status: 200, body: { open: true, siteKey: SITE_KEY } } : { status: 201, body: { key: KEY, username: "Guest#7" } };
    }
    const [scheme, key = ""] = (call.headers.authorization ?? "").split(" ");
    if (scheme === "Device" && (!open || key !== KEY)) return refusal(401, "unauthorized", "this device key is not valid");
    if (path === "/api/auth/me" && scheme !== undefined) return me(scheme === "Device");
    if (path === "/api/jlards/constants" && jlards) return { status: 200, body: { open: true } };
    if (path === "/api/queue" && method === "POST") {
      const { mode } = call.body as { mode: string };
      return { status: 200, body: { ticketId: "tk-1", status: "open", matchId: null, seriesId: null, mode } };
    }
    if (path === "/api/queue") return { status: 200, body: { cancelled: 1 } };
    if (path === "/api/lobbies" && method === "GET") return { status: 200, body: { lobbies: [] } };
    if (path === "/api/duos/live") return { status: 200, body: { matchId: null } };
    if (path === "/api/decks") return { status: 200, body: { catalogVersion: "v1", decks: [], trios: [], limits: { decks: 10, trios: 5, nameLength: 40 } } };
    if (path === "/api/collection") return { status: 200, body: { catalogVersion: "v1", entries: [] } };
    return scheme === "Device" ? refusal(403, "device_forbidden", "this needs an account; sign up to use it") : undefined;
  });
}

async function openAt(path: string, testid: string): Promise<HTMLElement> {
  at(path);
  render(<App />);
  return await screen.findByTestId(testid, undefined, SLOW);
}

/** The one screen, answered. */
async function passScreen(): Promise<void> {
  await screen.findByTestId(guestTestid.screen, undefined, SLOW);
  await check.pass();
  fireEvent.change(screen.getByTestId(consentTestid.birthMonth), { target: { value: "1" } });
  fireEvent.change(screen.getByTestId(consentTestid.birthYear), { target: { value: String(utcToday().year - MIN_ACCOUNT_AGE_YEARS - 1) } });
  fireEvent.click(screen.getByTestId(consentTestid.agree));
  fireEvent.click(screen.getByTestId(guestTestid.submit));
}

/** Presses a card until it opens: a first press picks it, where a panel stands beside the cards. */
function open(testid: string): void {
  const card = screen.getByTestId(testid);
  if (card.getAttribute("aria-current") !== "true") fireEvent.click(card);
  fireEvent.click(card);
}

const queued = (server: StubServer): unknown[] => server.to("POST", "/api/queue").map((call) => call.body);

/** No request a guest's screens make is one the server refuses them. */
function expectNothingForbidden(server: StubServer): void {
  const allowed = ["/api/auth/me", "/api/queue", "/api/lobbies", "/api/duos/live"];
  const asked = server.calls.filter((call) => (call.headers.authorization ?? "").startsWith("Device ")).map((call) => call.path);
  expect([...new Set(asked)].filter((path) => !allowed.includes(path))).toEqual([]);
}

let check: TurnstileStub;

beforeEach(() => {
  window.localStorage.clear();
  window.sessionStorage.clear();
  noteGuestPlay(null);
  check = stubTurnstile();
});

afterEach(() => {
  cleanup();
  forgetQueued();
  noteGuestPlay(null);
  noteJlardsOpen(null);
  vi.unstubAllGlobals();
  window.localStorage.clear();
  window.sessionStorage.clear();
});

describe("R10420004 a client learns whether guest play is on", () => {
  it("R10420004 while it is off, a visitor's Play page and title screen are as they were", async () => {
    const server = serve({ open: false });
    const online = await openAt("/play", playTestid.online);
    await waitFor(() => {
      expect(server.to("GET", "/api/device-accounts")).toHaveLength(1);
    });
    await waitFor(() => {
      expect(online).toHaveTextContent("Sign in or create an account to play online.");
    });
    expect(screen.queryByTestId(playTestid.playNow)).toBeNull();
    expect(screen.queryByTestId(playGroupTestid("online"))).toBeNull();
    expect(screen.queryByTestId(playTestid.casual)).toBeNull();
    cleanup();
    await openAt("/", landingTestid.signIn);
    expect(screen.queryByTestId(landingTestid.visitor)).toBeNull();
  });

  it("R10420004 a read that fails says nothing, and the page stands as it is", async () => {
    const server = serve({ special: ({ path }) => (path === "/api/device-accounts" ? refusal(503, "unavailable", "later") : undefined) });
    const online = await openAt("/play", playTestid.online);
    await waitFor(() => {
      expect(online).toHaveTextContent("Sign in or create an account to play online.");
    });
    expect(server.to("GET", "/api/device-accounts")).toHaveLength(1);
    expect(screen.queryByTestId(playTestid.playNow)).toBeNull();
  });

  it("R10420004 before the answer, the Play page doesn't say that playing online needs an account", async () => {
    let answer: (reply: Reply) => void = () => undefined;
    const held = new Promise<Reply>((resolve) => {
      answer = resolve;
    });
    serve({ special: ({ path }) => (path === "/api/device-accounts" ? held : undefined) });
    const online = await openAt("/play", playTestid.online);
    expect(online).not.toHaveTextContent("to play online");
    expect(screen.getByTestId(playTestid.signIn)).toBeVisible();
    answer({ status: 200, body: { open: true, siteKey: SITE_KEY } });
    await screen.findByTestId(playTestid.playNow);
  });

  it.each([true, false])("R10420004 a person's own account read says it: %s", async (isOn) => {
    window.localStorage.setItem(E2E_SESSION_STORAGE_KEY, JSON.stringify({ accessToken: "tok" }));
    const server = serve({ open: isOn });
    await openAt("/play", playTestid.hub);
    expect(screen.queryAllByTestId(playTestid.casual)).toHaveLength(isOn ? 1 : 0);
    expect(server.to("GET", "/api/device-accounts")).toHaveLength(0);
  });
});

describe("R10420005 a visitor's Play page while guest play is on", () => {
  it("R10420005 Play now goes through the one screen into a Casual game of All random, and asks nothing the server refuses", async () => {
    const server = serve();
    fireEvent.click(await openAt("/play", playTestid.playNow));
    await passScreen();
    await waitFor(() => {
      expect(queued(server)).toEqual([{ mode: "random", ranked: false }]);
    }, SLOW);
    expect(await screen.findByTestId(menuShellTestid.queue, undefined, SLOW)).toBeInTheDocument();
    expect(screen.getByTestId(playTestid.playNow)).toBeDisabled();
    expectNothingForbidden(server);
  });

  it("R10420005 a device with its guest goes straight in, and searches only when it is asked to", async () => {
    keepGuest(KEY);
    const server = serve();
    await openAt("/play", playTestid.playNow);
    await waitFor(() => {
      expect(server.to("GET", "/api/auth/me")).not.toHaveLength(0);
    });
    expect(queued(server)).toEqual([]);
    fireEvent.click(await screen.findByTestId(playTestid.playNow));
    await waitFor(() => {
      expect(queued(server)).toHaveLength(1);
    }, SLOW);
    expect(check.drawn).toHaveLength(0);
  });

  it("R10420005 a guest whose account is gone sees the page any visitor sees", async () => {
    keepGuest(`${DEVICE_KEY_PREFIX}gone`);
    const server = serve();
    await openAt("/play", playTestid.playNow);
    await waitFor(() => {
      expect(server.to("GET", "/api/auth/me")).toHaveLength(1);
    });
    fireEvent.click(await screen.findByTestId(playTestid.playNow));
    expect(await screen.findByTestId(guestTestid.screen, undefined, SLOW)).toBeInTheDocument();
  });

  it("R10420005 Casual lets a guest pick a ready-made deck for Best of 1", async () => {
    keepGuest(KEY);
    const server = serve();
    await openAt("/play", playTestid.casual);
    open(playTestid.casual);
    const panel = await screen.findByTestId(playTestid.queuePanel, undefined, SLOW);
    expect(panel).toHaveTextContent("No rank is at stake, win or lose.");
    const mode = within(panel).getByTestId<HTMLSelectElement>(playTestid.casualMode);
    expect([...mode.options].map((option) => option.value)).toEqual(["random", "bo1"]);
    fireEvent.change(mode, { target: { value: "bo1" } });
    fireEvent.click(within(panel).getByTestId(playTestid.queue));
    await waitFor(() => {
      expect(queued(server)).toEqual([{ mode: "bo1", readyDeck: READY_DECKS[0]?.id, ranked: false }]);
    }, SLOW);
    expectNothingForbidden(server);
  });

  it("R10637000 Casual offers a guest Jlore Jlards where it is open", async () => {
    keepGuest(KEY);
    const server = serve({ jlards: true });
    await openAt("/play", playTestid.casual);
    expect(screen.getByTestId(playTestid.modeJlards)).not.toHaveTextContent("Needs an account");
    open(playTestid.casual);
    const panel = await screen.findByTestId(playTestid.queuePanel, undefined, SLOW);
    const mode = within(panel).getByTestId<HTMLSelectElement>(playTestid.casualMode);
    expect([...mode.options].map((option) => option.value).sort()).toEqual(["bo1", "jlards", "random"]);
    fireEvent.change(mode, { target: { value: "jlards" } });
    fireEvent.click(within(panel).getByTestId(playTestid.queue));
    await waitFor(() => {
      expect(queued(server)).toEqual([{ mode: "jlards", ranked: false }]);
    }, SLOW);
  });

  it("R10420005 every card that needs an account is shown, says so, and leads to sign in", async () => {
    keepGuest(KEY);
    serve();
    await openAt("/play", playTestid.casual);
    for (const testid of [playTestid.modeBo1, playTestid.daily]) {
      expect(screen.getByTestId(testid)).toHaveTextContent("Needs an account");
    }
    for (const testid of [playTestid.casual, playTestid.practice]) {
      expect(screen.getByTestId(testid)).not.toHaveTextContent("Needs an account");
    }
    open(playTestid.modeBo1);
    expect(await screen.findByTestId(loginTestid.email, undefined, SLOW)).toBeInTheDocument();
  });

  it("R10420005 the private lobby card goes through the one screen to a lobby of a mode a guest plays", async () => {
    const special: Handler = ({ method, path }) => (method === "POST" && path === "/api/lobbies" ? refusal(503, "unavailable", "later") : undefined);
    const server = serve({ special });
    await openAt("/play", playTestid.playNow);
    open(playTestid.lobby);
    await passScreen();
    fireEvent.click((await screen.findAllByTestId(lobbyTestid.create, undefined, SLOW))[0] as HTMLElement);
    await waitFor(() => {
      expect(server.to("POST", "/api/lobbies").map((call) => call.body)).toEqual([{ format: "duel", mode: "bo1" }]);
    }, SLOW);
    expect(queued(server)).toEqual([]);
  });

  it("R10637001 a guest opens a co-op and a 2v2 lobby too, and asks nothing the server refuses", async () => {
    keepGuest(KEY);
    const special: Handler = ({ method, path }) => (method === "POST" && path === "/api/lobbies" ? refusal(503, "unavailable", "later") : undefined);
    const server = serve({ special });
    await openAt("/play", playTestid.playNow);
    open(playTestid.lobby);
    fireEvent.click((await screen.findAllByTestId(lobbyTestid.create, undefined, SLOW))[1] as HTMLElement);
    await waitFor(() => {
      expect(screen.getByTestId(lobbyTestid.create2v2)).toBeEnabled();
      expect(server.to("POST", "/api/lobbies")).toHaveLength(1);
    }, SLOW);
    fireEvent.click(screen.getByTestId(lobbyTestid.create2v2));
    await waitFor(() => {
      expect(server.to("POST", "/api/lobbies").map((call) => call.body)).toEqual([{ format: "coop", difficulty: "medium" }, { format: "2v2" }]);
    }, SLOW);
    expectNothingForbidden(server);
  });
});

describe("R10420005 Casual with an account, and the title screen", () => {
  it("R10420005 a person's Casual stands beside ranked, queues unranked, and leaves their ranked pick alone", async () => {
    window.localStorage.setItem(E2E_SESSION_STORAGE_KEY, JSON.stringify({ accessToken: "tok" }));
    const server = serve();
    await openAt("/play", playTestid.casual);
    expect(screen.queryByTestId(playTestid.playNow)).toBeNull();
    expect(within(screen.getByTestId(playGroupTestid("online"))).getByTestId(playTestid.modeBo1)).not.toHaveTextContent("Needs an account");
    open(playTestid.casual);
    const panel = await screen.findByTestId(playTestid.queuePanel, undefined, SLOW);
    const mode = within(panel).getByTestId<HTMLSelectElement>(playTestid.casualMode);
    expect([...mode.options].map((option) => option.value)).toContain("bo3");
    fireEvent.click(within(panel).getByTestId(playTestid.queue));
    await waitFor(() => {
      expect(queued(server)).toEqual([{ mode: "random", ranked: false }]);
    }, SLOW);
    expect(screen.queryByTestId(playTestid.lastUsed)).toBeNull();
    expect(window.localStorage.getItem(CASUAL_GAMES_KEY)).toBeNull();
  });

  it("R10420005 the title screen tells a visitor they can play right away, and opens Create account", async () => {
    serve();
    const line = await openAt("/", landingTestid.visitor);
    expect(line).toHaveTextContent("Play right away, no account needed. Make an account to make progress and earn skins.");
    fireEvent.click(within(line).getByTestId(landingTestid.makeAccount));
    expect(await screen.findByRole("heading", { name: "Create account" }, SLOW)).toBeInTheDocument();
  });
});
