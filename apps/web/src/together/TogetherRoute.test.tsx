// #936 S8: `/together`, the Friends page (B54–B56, B59; R3732002: five tabs). It renders what the social routes
// answer and sends intent (rule 7), against a stubbed `fetch`
// (`test/stubServer.ts`). R5659000: an accepted request tells the toast's listeners which one was answered. R9144000: so does an opened replay.

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";

import { SPECTATE_DELAY_MS } from "@jackioh/server-config";

import { MS_PER_SECOND } from "../game/clockConstants.ts";
import { manualClock } from "../game/deckbuilder/testkit.ts";
import { replayTestid } from "../replay/ReplayPlayer.tsx";
import { fakeSockets } from "../test/fakeSocket.ts";
import { openFriendMenu, pressFriendMenuItem } from "../test/friendMenu.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import type { Friend, FriendRequest, PlayerRef, RecentOpponent, SharedReplay } from "../net/social.ts";
import { skeletonTestid } from "../skeleton/Skeleton.tsx";
import { pressBack } from "../test/history.ts";
import { foldedReplaySteps } from "../test/replay.ts";
import { settle } from "../test/settle.ts";
import { expectSkeleton } from "../test/skeleton.ts";
import { expectLoadFailed } from "../test/failed.ts";
import { at, meBody, must, refusal, signIn, stubServer, wholeText, type Call, type Handler, type Reply, type StubServer } from "../test/stubServer.ts";
import { UNDO_REPEAT_MS, UNDO_WINDOW_MS, type UndoTimer } from "../undo/hold.ts";
import { UNDO_TOAST, UNDO_TOAST_UNDO } from "../undo/UndoToast.tsx";
import { navigate } from "../net/navigate.ts";
import { sharedWithMePath } from "./anchors.ts";
import { setSocialSocketFactory } from "./socialSocket.ts";
import { expectOnePageTitle } from "../test/pageTitle.ts";
import { FRIENDS_POLL_MS } from "./config.ts";
import { stopFollowingChallenge } from "./follow.ts";
import { takeInviteRefusal } from "../lobby/inviteRefusal.ts";
import { lobbyTestid } from "../lobby/testids.ts";
import { challengeKindTestid, togetherTestid } from "./testids.ts";
import type { FriendsSection } from "./anchors.ts";
import { onNotificationGonePush } from "./socialPoll.ts";
import { TogetherRoute } from "./TogetherRoute.tsx";
import { press } from "../test/ui.ts";

const { App, resetUsernamePromptForTests } = await import("../main.tsx");

/** A stubbed round trip plus a lazy route chunk can outrun the 1 s default under load. */
const SLOW = { timeout: 5_000 } as const;

const TESTID = {
  addInput: "together-add-input",
  addSubmit: "together-add-submit",
  friendRow: "together-friend-row",
  requestAccept: "together-request-accept",
  requestDecline: "together-request-decline",
  challenge: "together-challenge",
  challengeForm: "together-challenge-form",
  challengeModeBo1: "together-challenge-mode-bo1",
  challengeDeck: "together-challenge-deck",
  challengeSend: "together-challenge-send",
  challengeClose: "together-challenge-close",
  watch: "together-watch",
  chatOpen: "together-chat-open",
  chatInput: "chat-input",
  sharedRetry: "together-shared-retry",
  sharedRow: "together-shared-row",
  friendsError: "together-friends-error",
  friendsRetry: "together-friends-retry",
} as const;

const ME: PlayerRef = { profileId: "profile-1", username: "Me#1" };
const SINCE = "2026-10-01T00:00:00.000Z";

const ANN: Friend = { profileId: "f-ann", username: "Ann#2", status: "online", matchId: null, watchable: false, since: SINCE };
const BOB: Friend = { profileId: "f-bob", username: "Bob#3", status: "inMatch", matchId: "m-bob", watchable: true, since: SINCE };
const CY: Friend = { profileId: "f-cy", username: "Cy#4", status: "offline", matchId: null, watchable: false, since: SINCE };
const DEE: Friend = { profileId: "f-dee", username: "Dee#5", status: "inMatch", matchId: "m-dee", watchable: false, since: SINCE };

const EVE: PlayerRef = { profileId: "p-eve", username: "Eve#6" };
const FAY: PlayerRef = { profileId: "p-fay", username: "Fay#7" };
const GUS: PlayerRef = { profileId: "p-gus", username: "Gus#8" };

const INCOMING: FriendRequest = { requestId: "rq-in", from: EVE, to: ME, createdAt: "2026-10-14T09:00:00.000Z" };
const OUTGOING: FriendRequest = { requestId: "rq-out", from: ME, to: FAY, createdAt: "2026-10-14T09:01:00.000Z" };

const SHARED: SharedReplay = {
  matchId: "m-shared-1",
  sharer: { profileId: ANN.profileId, username: ANN.username },
  createdAt: "2026-10-14T08:00:00.000Z",
  endedAt: "2026-10-14T07:50:00.000Z",
};

type World = {
  status: "active" | "pending";
  friends: Friend[];
  incoming: FriendRequest[];
  outgoing: FriendRequest[];
  blocked: PlayerRef[];
  shared: SharedReplay[];
  recent: RecentOpponent[];
};

function world(over: Partial<World> = {}): World {
  return {
    status: "active",
    friends: [ANN, BOB, CY, DEE],
    incoming: [INCOMING],
    outgoing: [OUTGOING],
    blocked: [GUS],
    shared: [SHARED],
    recent: [],
    ...over,
  };
}

const DECKS = {
  catalogVersion: "v1",
  decks: [{ id: "d-aggro", name: "Aggro", cards: [], catalogVersion: "v1", portrait: null, createdAt: 0, updatedAt: 0 }],
  trios: [],
  limits: { decks: 20, trios: 10, nameLength: 40 },
};

function serve(state: World, special?: Handler): StubServer {
  return stubServer((call) => {
    const answer = special?.(call);
    if (answer !== undefined) return answer;
    const { method, path } = call;
    if (path === "/api/auth/me") {
      const profile = { id: ME.profileId, status: state.status };
      return { status: 200, body: meBody({ profile, needsInviteCode: state.status === "pending", email: "me@example.test" }) };
    }
    if (method === "GET" && path === "/api/friends") {
      return {
        status: 200,
        body: { friends: state.friends, incoming: state.incoming, outgoing: state.outgoing, blocked: state.blocked },
      };
    }
    if (method === "GET" && path === "/api/social") return { status: 200, body: { incoming: [], outgoing: [], unread: {} } };
    if (method === "GET" && path === "/api/replays/shared") return { status: 200, body: { shared: state.shared } };
    if (method === "GET" && path === "/api/friends/recent") return { status: 200, body: { recent: state.recent } };
    if (method === "GET" && path.startsWith("/api/chat/")) return { status: 200, body: { messages: [], nextCursor: null } };
    if (method === "GET" && path === "/api/duos/live") return { status: 200, body: { matchId: null } };
    if (method === "GET" && path === "/api/decks") return { status: 200, body: DECKS };
    if (method === "GET" && path === "/api/catalog") return { status: 200, body: { version: "v1", defs: {} } };
    if (method === "GET" && path === "/api/collection") return { status: 200, body: { catalogVersion: "v1", entries: [] } };
    if (method === "POST" && path === "/api/presence") return { status: 204 };
    if (method === "POST" && path === "/api/friends/requests") return { status: 201, body: { requestId: "rq-new" } };
    if (method === "POST" && /^\/api\/friends\/requests\/[^/]+\/accept$/.test(path)) {
      const friend: Friend = { ...EVE, status: "online", matchId: null, watchable: false, since: SINCE };
      return { status: 200, body: { friend } };
    }
    if (method === "POST" && path.endsWith("/decline")) return { status: 204 };
    if (method === "POST" && path === "/api/blocks") return { status: 204 };
    if (method === "DELETE") return { status: 204 };
    return undefined;
  });
}

beforeEach(() => {
  window.localStorage.clear();
  resetUsernamePromptForTests();
  at("/together");
  const yes = vi.fn(() => true);
  vi.stubGlobal("confirm", yes);
  if (window.confirm !== yes) Object.defineProperty(window, "confirm", { value: yes, configurable: true, writable: true });
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  window.localStorage.clear();
});

/** The Friends tab when no `section`; Offline is collapsed there, so it is opened first (R3732002). */
async function renderPage(
  state: World = world(),
  special?: (call: Call) => Reply | undefined,
  undoTimer?: UndoTimer,
  section: FriendsSection = "friends",
): Promise<StubServer> {
  signIn("tok-together");
  if (section !== "friends") at(`/together?section=${section}`);
  const server = serve(state, special);
  render(<TogetherRoute {...(undoTimer === undefined ? {} : { undoTimer })} />);
  if (section !== "friends") {
    await waitFor(() => {
      expect(screen.getByTestId(togetherTestid.root)).toHaveAttribute("data-section", section);
    }, SLOW);
    if (section === "requests" && state.incoming.length + state.outgoing.length > 0) {
      await screen.findAllByTestId(togetherTestid.requestRow, undefined, SLOW);
    }
    if (section === "blocked" && state.blocked.length > 0) await screen.findAllByTestId(togetherTestid.blockedRow, undefined, SLOW);
    return server;
  }
  if (state.friends.length > 0) {
    await waitFor(() => {
      expect(screen.getAllByTestId(TESTID.friendRow).length).toBeGreaterThan(0);
    }, SLOW);
    const toggle = screen.queryByTestId(togetherTestid.offlineToggle);
    if (toggle !== null && toggle.getAttribute("aria-expanded") !== "true") fireEvent.click(toggle);
    await waitFor(() => {
      expect(screen.getAllByTestId(TESTID.friendRow)).toHaveLength(state.friends.length);
    }, SLOW);
  } else {
    await screen.findByTestId(TESTID.addInput, undefined, SLOW);
  }
  return server;
}

function rows(): HTMLElement[] {
  return screen.queryAllByTestId(TESTID.friendRow);
}

function rowOf(friend: PlayerRef): HTMLElement {
  return must(
    rows().find((row) => (row.textContent ?? "").includes(friend.username)),
    `the friend row of ${friend.username}`,
  );
}

function incomingRequestRow(): HTMLElement {
  return must(
    screen.queryAllByTestId(togetherTestid.requestRow).find((row) => row.getAttribute("data-direction") === "incoming"),
    "the incoming request's row",
  );
}

function offers(row: HTMLElement, testid: string): boolean {
  const control = within(row).queryByTestId(testid);
  if (control === null) return false;
  if ((control as HTMLButtonElement).disabled === true) return false;
  return control.getAttribute("aria-disabled") !== "true";
}

function buttonNear(text: string, name: RegExp): HTMLElement {
  for (const anchor of screen.getAllByText(wholeText(text))) {
    let node: HTMLElement | null = anchor;
    for (let depth = 0; node !== null && depth < 6; depth += 1) {
      const found = within(node).queryAllByRole("button", { name });
      if (found.length === 1) return must(found[0], "the button");
      if (found.length > 1) break;
      node = node.parentElement;
    }
  }
  throw new Error(`no single button ${String(name)} near "${text}"`);
}

/** The control nearest `text`, in a container holding no other friend row, request or co-op control. */
function controlNear(text: string): HTMLElement {
  const foreign = `[data-testid="${TESTID.friendRow}"], [data-testid^="together-request-"], [data-testid^="lobby-"]`;
  for (const anchor of screen.getAllByText(wholeText(text))) {
    let node: HTMLElement | null = anchor;
    for (let depth = 0; node !== null && depth < 6; depth += 1) {
      if (node.matches("button, a[href]")) return node;
      if (node.querySelector(foreign) !== null) break;
      const control = node.querySelector<HTMLElement>("button, a[href]");
      if (control !== null) return control;
      node = node.parentElement;
    }
  }
  throw new Error(`no control beside "${text}"`);
}

/** A link by its href; anything else by clicking it and watching the address bar. */
async function expectLeadsTo(control: HTMLElement, path: string): Promise<void> {
  const link = control.closest("a");
  if (link !== null && link.hasAttribute("href")) {
    expect(new URL(link.href, window.location.origin).pathname).toBe(path);
    return;
  }
  fireEvent.click(control);
  await waitFor(() => {
    expect(window.location.pathname).toBe(path);
  }, SLOW);
}

/** Click, and confirm the page's own dialog if it asks. */
async function clickConfirmed(control: HTMLElement, done: () => boolean): Promise<void> {
  fireEvent.click(control);
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
  if (done()) return;
  const dialog = screen.queryByRole("alertdialog") ?? screen.queryByRole("dialog");
  if (dialog === null) return;
  const confirm = within(dialog)
    .queryAllByRole("button")
    .find((button) => /remove|block|yes|confirm|ok/i.test(button.textContent ?? ""));
  if (confirm !== undefined) fireEvent.click(confirm);
}

const IN_MATCH = /in[\s_-]?(a\s)?(match|game)|playing/i;

describe("R3732002 /together is Friends with five tabs", () => {
  it("R3732002 the page has the five tabs, the friends first, and a press on one moves ?section= in place", async () => {
    await renderPage();
    const tabs = screen.getAllByRole("tab");
    expect(tabs.map((tab) => tab.textContent)).toEqual(["Friends", "Requests", "Recently played", "Blocked", "Shared with me"]);
    expect(screen.getByRole("tab", { name: "Friends" })).toHaveAttribute("aria-selected", "true");
    expect(screen.getByTestId(togetherTestid.root)).toHaveAttribute("data-section", "friends");

    fireEvent.click(screen.getByRole("tab", { name: "Recently played" }));
    await waitFor(() => {
      expect(screen.getByTestId(togetherTestid.root)).toHaveAttribute("data-section", "recent");
    }, SLOW);
    expect(window.location.pathname).toBe("/together");
    expect(window.location.search).toBe("?section=recent");
    expect(screen.getByRole("tab", { name: "Recently played" })).toHaveAttribute("aria-selected", "true");
  });

  it("R3732002 the Friends tab shows the requests, in a game, online and offline groups in order, each with its count", async () => {
    await renderPage();
    const groups = screen.getAllByTestId(togetherTestid.group);
    expect(groups.map((group) => group.getAttribute("data-group"))).toEqual(["requests", "inGame", "online", "offline"]);
    expect(groups.map((group) => within(group).getByRole("heading").textContent?.replace(/[▸▾]\s*/u, ""))).toEqual([
      "Requests (1)",
      "In a game (2)",
      "Online (1)",
      "Offline (1)",
    ]);
    expect(within(groups[0] as HTMLElement).getAllByTestId(TESTID.requestAccept)).toHaveLength(1);
    expect(within(groups[0] as HTMLElement).getAllByTestId(TESTID.requestDecline)).toHaveLength(1);
    expect(screen.queryAllByTestId(togetherTestid.requestBlock)).toHaveLength(0);
    expect(within(groups[1] as HTMLElement).getAllByTestId(TESTID.friendRow).map((row) => row.getAttribute("data-profile-id"))).toEqual(["f-bob", "f-dee"]);
    expect(within(groups[2] as HTMLElement).getAllByTestId(TESTID.friendRow).map((row) => row.getAttribute("data-profile-id"))).toEqual(["f-ann"]);
    expect(within(groups[3] as HTMLElement).getAllByTestId(TESTID.friendRow).map((row) => row.getAttribute("data-profile-id"))).toEqual(["f-cy"]);
    for (const row of rows()) {
      const primaries = [TESTID.watch, TESTID.challenge, togetherTestid.join].filter((testid) => within(row).queryByTestId(testid) !== null);
      expect(primaries, row.getAttribute("data-profile-id") ?? "").toHaveLength(1);
    }
  });

  it("R3732002 each tab opens by ?section=, and #shared still opens Shared with me", async () => {
    for (const section of ["requests", "recent", "blocked", "shared"] as const) {
      await renderPage(world(), undefined, undefined, section);
      expect(screen.getByRole("tab", { name: { requests: "Requests", recent: "Recently played", blocked: "Blocked", shared: "Shared with me" }[section] })).toHaveAttribute(
        "aria-selected",
        "true",
      );
      cleanup();
    }
    at("/together?section=nope");
    signIn("tok-together");
    serve(world());
    render(<TogetherRoute />);
    await waitFor(() => {
      expect(screen.getByTestId(togetherTestid.root)).toHaveAttribute("data-section", "friends");
    }, SLOW);
    cleanup();

    at("/together#shared");
    serve(world());
    render(<TogetherRoute />);
    await waitFor(() => {
      expect(screen.getByTestId(togetherTestid.root)).toHaveAttribute("data-section", "shared");
    }, SLOW);
    expect(await screen.findByTestId(TESTID.sharedRow, undefined, SLOW)).toBeInTheDocument();
  });

  it("R3732002 the Requests tab lists the requests in and then out", async () => {
    await renderPage(world(), undefined, undefined, "requests");
    const rowsOf = screen.getAllByTestId(togetherTestid.requestRow);
    expect(rowsOf.map((row) => row.getAttribute("data-direction"))).toEqual(["incoming", "outgoing"]);
  });
});

describe("R3732000 Recently played", () => {
  const HAL: RecentOpponent = { profileId: "p-hal", username: "Hal#9", playedAt: "2026-11-10T10:00:00.000Z" };
  const IVY: RecentOpponent = { profileId: "p-ivy", username: "Ivy#10", playedAt: "2026-11-09T10:00:00.000Z" };

  it("R3732000 the tab lists the opponents the server names, newest first, each with Add friend", async () => {
    const server = await renderPage(world({ recent: [HAL, IVY] }), undefined, undefined, "recent");
    const listed = await screen.findAllByTestId(togetherTestid.recentRow, undefined, SLOW);
    expect(listed.map((row) => row.getAttribute("data-profile-id"))).toEqual(["p-hal", "p-ivy"]);
    expect(server.to("GET", "/api/friends/recent")).toHaveLength(1);
    expect(listed[0]).toHaveTextContent("Hal#9");
    for (const row of listed) expect(within(row).getByTestId(togetherTestid.recentAdd)).toHaveTextContent("Add friend");
  });

  it("R3732000 Add friend sends the request the add form sends, and shows the server's refusal in its own words", async () => {
    let refuse = true;
    const server = await renderPage(
      world({ recent: [HAL] }),
      (call) =>
        call.method === "POST" && call.path === "/api/friends/requests" && refuse
          ? refusal(409, "friend_cap", "Their friend list is full.")
          : undefined,
      undefined,
      "recent",
    );
    const row = await screen.findByTestId(togetherTestid.recentRow, undefined, SLOW);
    fireEvent.click(within(row).getByTestId(togetherTestid.recentAdd));
    expect(await within(row).findByRole("alert", undefined, SLOW)).toHaveTextContent("Their friend list is full.");
    expect(within(row).getByTestId(togetherTestid.recentAdd)).toBeEnabled();

    refuse = false;
    fireEvent.click(within(row).getByTestId(togetherTestid.recentAdd));
    await waitFor(() => {
      expect(within(row).getByTestId(togetherTestid.recentAdd)).toHaveTextContent("Request sent");
    }, SLOW);
    expect(within(row).getByTestId(togetherTestid.recentAdd)).toBeDisabled();
    expect(server.to("POST", "/api/friends/requests").map((call) => call.body)).toEqual([{ username: "Hal#9" }, { username: "Hal#9" }]);
  });

  it("R3732000 with nobody to list the tab says so, and a failed read offers Try again", async () => {
    await renderPage(world({ recent: [] }), undefined, undefined, "recent");
    expect(await screen.findByTestId(togetherTestid.noRecent, undefined, SLOW)).toBeInTheDocument();
    cleanup();

    let down = true;
    await renderPage(
      world({ recent: [HAL] }),
      (call) => (down && call.method === "GET" && call.path === "/api/friends/recent" ? refusal(500, "internal", "Something went wrong.") : undefined),
      undefined,
      "recent",
    );
    expect(await screen.findByTestId(togetherTestid.recentError, undefined, SLOW)).toHaveTextContent("Something went wrong.");
    down = false;
    fireEvent.click(screen.getByTestId(togetherTestid.recentRetry));
    expect(await screen.findByTestId(togetherTestid.recentRow, undefined, SLOW)).toHaveAttribute("data-profile-id", "p-hal");
  });
});

describe("B54 /together is gated as /play is", () => {
  it("B54 anonymous: /together sends the browser to /login", async () => {
    serve(world());
    at("/together");
    render(<App />);
    await waitFor(() => {
      expect(window.location.pathname).toBe("/login");
    }, SLOW);
    expect(screen.queryByTestId(TESTID.addInput)).toBeNull();
  });

  it("B54 a pending account visiting /together lands on /invite, never on the page", async () => {
    signIn("tok-together");
    serve(world({ status: "pending" }));
    at("/together");
    render(<App />);
    await waitFor(() => {
      expect(window.location.pathname).toBe("/invite");
    }, SLOW);
    expect(screen.queryByTestId(TESTID.addInput)).toBeNull();
  });

  it("B54 a token the server no longer accepts is the same as having none", async () => {
    signIn("tok-together");
    stubServer((call) =>
      call.path === "/api/auth/me" ? refusal(401, "unauthorized", "Sign in first.") : undefined,
    );
    at("/together");
    render(<App />);
    await waitFor(() => {
      expect(window.location.pathname).toBe("/login");
    }, SLOW);
  });

  it("B54 an active account stays on /together and gets the page", async () => {
    signIn("tok-together");
    serve(world());
    at("/together");
    render(<App />);
    expect(await screen.findByTestId(TESTID.addInput, undefined, SLOW)).toBeInTheDocument();
    expect(window.location.pathname).toBe("/together");
  });
});

describe("B55 the friends list", () => {
  it("R3223000 the page has one visible h1, the PageTitle, and the wordmark is no heading", async () => {
    await renderPage();
    expectOnePageTitle("Friends");
    expect(screen.queryByRole("heading", { name: "JackiOh" })).toBeNull();
  });

  it("B55 lists one row per friend, each with the friend's name#tag", async () => {
    await renderPage();
    const names = rows().map((row) => row.textContent ?? "");
    for (const friend of [ANN, BOB, CY, DEE]) {
      expect(names.some((text) => text.includes(friend.username)), friend.username).toBe(true);
    }
  });

  it("B55 each row shows the friend's status", async () => {
    await renderPage();
    expect(rowOf(ANN).outerHTML).toMatch(/online/i);
    expect(rowOf(CY).outerHTML).toMatch(/offline/i);
    expect(rowOf(BOB).outerHTML).toMatch(IN_MATCH);
    expect(rowOf(DEE).outerHTML).toMatch(IN_MATCH);
  });

  it("B55 a blocked player and a pending request are not friend rows", async () => {
    await renderPage();
    for (const other of [EVE, FAY, GUS]) {
      expect(rows().some((row) => (row.textContent ?? "").includes(other.username)), other.username).toBe(false);
    }
  });

  it("B55 a friends list the server refuses to read draws no friend row and no request control", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    signIn("tok-together");
    const server = serve(world(), (call) =>
      call.method === "GET" && call.path === "/api/friends" ? refusal(500, "internal", "Something went wrong.") : undefined,
    );
    render(<TogetherRoute />);
    await waitFor(() => {
      expect(server.to("GET", "/api/friends").length).toBeGreaterThan(0);
    }, SLOW);
    await settle({ advance: FRIENDS_POLL_MS + 1 });
    expect(server.to("GET", "/api/friends")).toHaveLength(2);
    expect(rows()).toHaveLength(0);
    expect(screen.queryAllByTestId(TESTID.requestAccept)).toHaveLength(0);
    expect(screen.queryAllByTestId(TESTID.challenge)).toHaveLength(0);
  });

  it("#1691 a friends list that could not be read offers Try again, which lists the friends", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    signIn("tok-together");
    let refused = true;
    const server = serve(world(), (call) =>
      refused && call.method === "GET" && call.path === "/api/friends" ? refusal(500, "internal", "Something went wrong.") : undefined,
    );
    render(<TogetherRoute />);
    expect(await screen.findByTestId(TESTID.friendsError, undefined, SLOW)).toHaveTextContent("Something went wrong.");
    expect(screen.getByTestId(TESTID.friendsRetry)).toBeEnabled();
    expect(rows()).toHaveLength(0);

    refused = false;
    fireEvent.click(screen.getByTestId(TESTID.friendsRetry));
    // Offline is collapsed: Bob, Dee and Ann are drawn, Cy waits behind its toggle.
    await waitFor(() => {
      expect(rows()).toHaveLength(3);
    }, SLOW);
    expect(screen.queryByTestId(TESTID.friendsError)).toBeNull();
    expect(screen.queryByTestId(TESTID.friendsRetry)).toBeNull();
    expect(server.to("GET", "/api/friends")).toHaveLength(2);
  });

  it("#1691 a rate-limited friends list holds Try again", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    signIn("tok-together");
    serve(world(), (call) =>
      call.method === "GET" && call.path === "/api/friends"
        ? { status: 429, body: { error: { code: "rate_limited", message: "Slow down.", details: { retryAfterMs: 60_000 } } } }
        : undefined,
    );
    render(<TogetherRoute />);
    // R7364000
    const failed = await screen.findByTestId(TESTID.friendsError, undefined, SLOW);
    expect(failed).toHaveTextContent(/Too many requests at once\. You can try again in \d+ s\./);
    expect(failed).toHaveTextContent("Error 429");
    expect(failed).not.toHaveTextContent("Slow down.");
    const retry = screen.getByTestId(TESTID.friendsRetry);
    expect(retry).toBeDisabled();
    expect(retry).toHaveTextContent(/Try again in \d+ s/);
  });

  it("B55 with no friends the page shows no friend row and still offers the add form", async () => {
    await renderPage(world({ friends: [] }));
    expect(rows()).toHaveLength(0);
    expect(screen.getByTestId(TESTID.addInput)).toBeInTheDocument();
    expect(screen.getByTestId(TESTID.addSubmit)).toBeInTheDocument();
  });

  it("#2115 the friends are a rows skeleton while their read is pending, then the rows", async () => {
    signIn("tok-together");
    serve(world({ friends: [ANN] }));
    render(<TogetherRoute />);
    expectSkeleton(screen.getByText("Loading your friends…"), "rows");

    await waitFor(() => {
      expect(rows()).toHaveLength(1);
    }, SLOW);
    expect(screen.queryByText("Loading your friends…")).toBeNull();
    expect(screen.queryByTestId(skeletonTestid.root)).toBeNull();
  });

  it("#2115 the shared replays are a rows skeleton while their read is pending, then the rows", async () => {
    signIn("tok-together");
    at("/together?section=shared");
    serve(world({ friends: [ANN], shared: [SHARED] }));
    render(<TogetherRoute />);
    expectSkeleton(screen.getByText("Loading…"), "rows");

    await screen.findByTestId(TESTID.sharedRow, undefined, SLOW);
    expect(screen.queryByText("Loading…")).toBeNull();
    expect(screen.queryByTestId(skeletonTestid.root)).toBeNull();
  });
});

describe("R7364000 Requests and Blocked say when the friends read is loading or has failed", () => {
  const TABS = [
    { section: "requests", row: togetherTestid.requestRow, empty: togetherTestid.noRequests },
    { section: "blocked", row: togetherTestid.blockedRow, empty: togetherTestid.noBlocked },
  ] as const;

  /** The page on `section` with no wait for its rows, which a pending or failed read never draws. */
  function open(section: FriendsSection, special: Handler): StubServer {
    signIn("tok-together");
    at(`/together?section=${section}`);
    const server = serve(world(), special);
    render(<TogetherRoute />);
    return server;
  }

  const friendsRead = (call: Call): boolean => call.method === "GET" && call.path === "/api/friends";

  it.each(TABS)("R7364000 the $section tab is a rows skeleton while the friends read is pending, then its rows", async ({ section, row, empty }) => {
    let answer: ((reply: Reply) => void) | undefined;
    open(section, (call) =>
      friendsRead(call)
        ? new Promise<Reply>((resolve) => {
            answer = resolve;
          })
        : undefined,
    );
    expectSkeleton(screen.getByText("Loading your friends…"), "rows");
    expect(screen.queryByTestId(empty)).toBeNull();

    await waitFor(() => {
      expect(answer).toBeDefined();
    }, SLOW);
    const { incoming, outgoing, blocked, friends } = world();
    act(() => {
      must(answer, "the held friends read")({ status: 200, body: { friends, incoming, outgoing, blocked } });
    });
    expect((await screen.findAllByTestId(row, undefined, SLOW)).length).toBeGreaterThan(0);
    expect(screen.queryByText("Loading your friends…")).toBeNull();
    expect(screen.queryByTestId(skeletonTestid.root)).toBeNull();
  });

  it.each(TABS)("R7364000 the $section tab's failed read says so once, and Try again fills the tab", async ({ section, row, empty }) => {
    let refused = true;
    const server = open(section, (call) => (refused && friendsRead(call) ? refusal(500, "internal", "Something went wrong.") : undefined));
    expectLoadFailed(await screen.findByTestId(TESTID.friendsError, undefined, SLOW), "Your friends didn't load.");
    expect(screen.getAllByTestId(TESTID.friendsError)).toHaveLength(1);
    expect(screen.queryByTestId(empty)).toBeNull();

    refused = false;
    fireEvent.click(screen.getByTestId(TESTID.friendsRetry));
    expect((await screen.findAllByTestId(row, undefined, SLOW)).length).toBeGreaterThan(0);
    expect(screen.queryByTestId(TESTID.friendsError)).toBeNull();
    expect(server.to("GET", "/api/friends")).toHaveLength(2);
  });

  it.each(TABS)("R7364000 a rate-limited friends read holds Try again on the $section tab", async ({ section }) => {
    open(section, (call) =>
      friendsRead(call) ? { status: 429, body: { error: { code: "rate_limited", message: "Slow down.", details: { retryAfterMs: 60_000 } } } } : undefined,
    );
    await screen.findByTestId(TESTID.friendsError, undefined, SLOW);
    expect(screen.getByTestId(TESTID.friendsRetry)).toBeDisabled();
    expect(screen.getByTestId(TESTID.friendsRetry)).toHaveTextContent(/Try again in \d+ s/);
  });

  it("R7364000 the challenges sent still show in Requests when the friends read failed", async () => {
    const live = { challengeId: "ch-1", roomCode: "ROOM01", mode: "bo1", from: ME, to: { profileId: ANN.profileId, username: ANN.username } };
    const rush = { challengeId: "ru-1", from: ME, to: { profileId: BOB.profileId, username: BOB.username } };
    open("requests", (call) => {
      if (friendsRead(call)) return refusal(500, "internal", "Something went wrong.");
      if (call.method === "GET" && call.path === "/api/social") {
        return { status: 200, body: { incoming: [], outgoing: [live], unread: {}, rush: { incoming: [], outgoing: [rush], battle: null } } };
      }
      return undefined;
    });
    expect(await screen.findByTestId(togetherTestid.outgoingChallenge, undefined, SLOW)).toHaveTextContent(ANN.username);
    expect(await screen.findByTestId(togetherTestid.outgoingRush, undefined, SLOW)).toHaveTextContent(BOB.username);
    expect(await screen.findByTestId(TESTID.friendsError, undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByTestId(togetherTestid.noRequests)).toBeNull();
  });

  it.each(TABS)("R2125000 a failed re-read behind a shown list says nothing on the $section tab", async ({ section, row }) => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    let refused = false;
    const server = open(section, (call) => (refused && friendsRead(call) ? refusal(500, "internal", "Something went wrong.") : undefined));
    const shown = (await screen.findAllByTestId(row, undefined, SLOW)).length;

    refused = true;
    await settle({ advance: FRIENDS_POLL_MS + 1 });
    expect(server.to("GET", "/api/friends")).toHaveLength(2);
    expect(screen.queryAllByTestId(row)).toHaveLength(shown);
    expect(screen.queryByTestId(TESTID.friendsError)).toBeNull();
  });
});

describe("B55 the add form", () => {
  it("B55 sends the typed name#tag as POST /api/friends/requests {username}", async () => {
    const server = await renderPage();
    fireEvent.change(screen.getByTestId(TESTID.addInput), { target: { value: "Hal#9" } });
    fireEvent.click(screen.getByTestId(TESTID.addSubmit));
    await waitFor(() => {
      expect(server.to("POST", "/api/friends/requests")).toHaveLength(1);
    }, SLOW);
    expect(server.to("POST", "/api/friends/requests")[0]?.body).toEqual({ username: "Hal#9" });
  });

  it("B55 an unknown name shows the server's refusal in its own words", async () => {
    const message = "Nobody goes by that name here.";
    await renderPage(world(), (call) =>
      call.method === "POST" && call.path === "/api/friends/requests" ? refusal(404, "not_found", message) : undefined,
    );
    fireEvent.change(screen.getByTestId(TESTID.addInput), { target: { value: "Nobody#1" } });
    fireEvent.click(screen.getByTestId(TESTID.addSubmit));
    await waitFor(() => {
      expect(document.body).toHaveTextContent(message);
    }, SLOW);
  });

  it.each([
    ["self", "That's you."],
    ["already_friends", "You are already friends."],
    ["already_requested", "You already asked them."],
    ["friend_cap", "Your friends list is full."],
  ])("B55 a 409 %s refusal is shown in the server's words", async (code, message) => {
    await renderPage(world(), (call) =>
      call.method === "POST" && call.path === "/api/friends/requests" ? refusal(409, code, message) : undefined,
    );
    fireEvent.change(screen.getByTestId(TESTID.addInput), { target: { value: "Ann#2" } });
    fireEvent.click(screen.getByTestId(TESTID.addSubmit));
    await waitFor(() => {
      expect(document.body).toHaveTextContent(message);
    }, SLOW);
  });

  it("B55 a rate-limited request (429) is shown in the server's words", async () => {
    const message = "Too many friend requests. Try again later.";
    await renderPage(world(), (call) =>
      call.method === "POST" && call.path === "/api/friends/requests" ? refusal(429, "rate_limited", message) : undefined,
    );
    fireEvent.change(screen.getByTestId(TESTID.addInput), { target: { value: "Hal#9" } });
    fireEvent.click(screen.getByTestId(TESTID.addSubmit));
    await waitFor(() => {
      expect(document.body).toHaveTextContent(message);
    }, SLOW);
  });

  it("B55 a refused request adds no friend row", async () => {
    await renderPage(world(), (call) =>
      call.method === "POST" && call.path === "/api/friends/requests" ? refusal(404, "not_found", "No such player.") : undefined,
    );
    fireEvent.change(screen.getByTestId(TESTID.addInput), { target: { value: "Nobody#1" } });
    fireEvent.click(screen.getByTestId(TESTID.addSubmit));
    await waitFor(() => {
      expect(document.body).toHaveTextContent("No such player.");
    }, SLOW);
    expect(rows()).toHaveLength(4);
    expect(rows().some((row) => (row.textContent ?? "").includes("Nobody#1"))).toBe(false);
  });
});

describe("B55 requests both ways and the blocked list", () => {
  it("B55 an incoming request offers Accept, which posts to its accept route", async () => {
    const server = await renderPage();
    const accepts = screen.getAllByTestId(TESTID.requestAccept);
    expect(accepts).toHaveLength(1);
    fireEvent.click(must(accepts[0], "accept"));
    await waitFor(() => {
      expect(server.to("POST", "/api/friends/requests/rq-in/accept")).toHaveLength(1);
    }, SLOW);
  });

  it("B55 an incoming request offers Decline, which posts to its decline route", async () => {
    const server = await renderPage();
    const declines = screen.getAllByTestId(TESTID.requestDecline);
    expect(declines).toHaveLength(1);
    fireEvent.click(must(declines[0], "decline"));
    await waitFor(() => {
      expect(server.to("POST", "/api/friends/requests/rq-in/decline")).toHaveLength(1);
    }, SLOW);
    expect(server.to("POST", "/api/friends/requests/rq-in/accept")).toHaveLength(0);
  });

  it("B55 an outgoing request offers no Accept or Decline: only the incoming one does", async () => {
    await renderPage(world({ incoming: [] }), undefined, undefined, "requests");
    expect(screen.queryAllByTestId(TESTID.requestAccept)).toHaveLength(0);
    expect(screen.queryAllByTestId(TESTID.requestDecline)).toHaveLength(0);
    expect(document.body).toHaveTextContent(FAY.username);
  });

  it("B55 an outgoing request offers Cancel, which deletes the request", async () => {
    const server = await renderPage(world(), undefined, undefined, "requests");
    fireEvent.click(buttonNear(FAY.username, /^cancel/i));
    await waitFor(() => {
      expect(server.to("DELETE", "/api/friends/requests/rq-out")).toHaveLength(1);
    }, SLOW);
  });

  it("B55 a blocked player is listed with Unblock, which deletes the block", async () => {
    const server = await renderPage(world(), undefined, undefined, "blocked");
    fireEvent.click(buttonNear(GUS.username, /^unblock/i));
    await waitFor(() => {
      expect(server.to("DELETE", "/api/blocks/p-gus")).toHaveLength(1);
    }, SLOW);
  });

  it("B55 a blocked player is offered no Challenge, Watch or Chat", async () => {
    await renderPage(world({ friends: [ANN] }), undefined, undefined, "blocked");
    expect(screen.getAllByTestId(togetherTestid.blockedRow)).toHaveLength(1);
    for (const testid of [TESTID.challenge, TESTID.watch, TESTID.chatOpen, togetherTestid.menu]) {
      expect(screen.queryAllByTestId(testid), testid).toHaveLength(0);
    }
  });

  it("#2684 a first press on an incoming request's Block sends nothing and asks, naming the sender", async () => {
    const server = await renderPage(world(), undefined, undefined, "requests");
    fireEvent.click(within(incomingRequestRow()).getByTestId(togetherTestid.requestBlock));
    await settle();
    expect(server.to("POST", "/api/blocks")).toHaveLength(0);
    const row = incomingRequestRow();
    expect(within(row).getByRole("alertdialog")).toHaveTextContent(`Block ${EVE.username}? Their request goes, and neither of you can reach the other.`);
    for (const testid of [togetherTestid.requestAccept, togetherTestid.requestDecline, togetherTestid.requestBlock]) {
      expect(within(row).queryByTestId(testid), testid).toBeNull();
    }
  });

  it("#2684 Block in the request's question sends one block of the sender", async () => {
    const server = await renderPage(world(), undefined, undefined, "requests");
    fireEvent.click(within(incomingRequestRow()).getByTestId(togetherTestid.requestBlock));
    fireEvent.click(within(incomingRequestRow()).getByTestId(togetherTestid.confirm));
    await waitFor(() => {
      expect(server.to("POST", "/api/blocks")).toHaveLength(1);
    }, SLOW);
    expect(server.to("POST", "/api/blocks")[0]?.body).toEqual({ profileId: EVE.profileId });
    await settle();
    expect(server.to("POST", "/api/blocks")).toHaveLength(1);
  });

  it("#2684 Keep in the request's question sends nothing and puts back Accept, Decline and Block", async () => {
    const server = await renderPage(world(), undefined, undefined, "requests");
    fireEvent.click(within(incomingRequestRow()).getByTestId(togetherTestid.requestBlock));
    fireEvent.click(within(incomingRequestRow()).getByTestId(togetherTestid.keep));
    await settle();
    expect(server.to("POST", "/api/blocks")).toHaveLength(0);
    expect(server.to("POST", "/api/friends/requests/rq-in/accept")).toHaveLength(0);
    expect(server.to("POST", "/api/friends/requests/rq-in/decline")).toHaveLength(0);
    const row = incomingRequestRow();
    expect(within(row).queryByRole("alertdialog")).toBeNull();
    for (const testid of [togetherTestid.requestAccept, togetherTestid.requestDecline, togetherTestid.requestBlock]) {
      expect(offers(row, testid), testid).toBe(true);
    }
  });
});

describe("B56 each friend row's controls", () => {
  it("B56 an online, idle friend is offered Challenge", async () => {
    await renderPage();
    expect(offers(rowOf(ANN), TESTID.challenge)).toBe(true);
  });

  it("B56 #3727 an offline friend is offered Challenge to a daily game, never a live one", async () => {
    await renderPage();
    expect(offers(rowOf(ANN), TESTID.challenge)).toBe(true);
    expect(within(rowOf(ANN)).getByTestId(TESTID.challenge)).toHaveAttribute("data-live", "true");
    expect(offers(rowOf(CY), TESTID.challenge)).toBe(true);
    expect(within(rowOf(CY)).getByTestId(TESTID.challenge)).toHaveAttribute("data-live", "false");
    fireEvent.click(within(rowOf(CY)).getByTestId(TESTID.challenge));
    const form = await screen.findByTestId(TESTID.challengeForm, undefined, SLOW);
    expect(form).toHaveAttribute("data-kind", "daily");
    expect(screen.getByTestId(challengeKindTestid("live"))).toBeDisabled();
    expect(screen.queryByTestId(TESTID.challengeModeBo1)).toBeNull();
  });

  it("B56 #3727 R3732002 a friend in a match is offered a daily challenge, never a live one: Daily on the row, or in the menu beside Watch", async () => {
    await renderPage();
    expect(offers(rowOf(DEE), TESTID.challenge)).toBe(true);
    expect(within(rowOf(DEE)).getByTestId(TESTID.challenge)).toHaveAttribute("data-live", "false");
    expect(within(rowOf(DEE)).getByTestId(TESTID.challenge)).toHaveAttribute("data-action", "daily");
    expect(within(rowOf(BOB)).queryByTestId(TESTID.challenge)).toBeNull();
    fireEvent.click(within(openFriendMenu(rowOf(BOB))).getByTestId(togetherTestid.daily));
    const form = await screen.findByTestId(TESTID.challengeForm, undefined, SLOW);
    expect(form).toHaveAttribute("data-kind", "daily");
    expect(screen.getByTestId(challengeKindTestid("live"))).toBeDisabled();
  });

  it("B56 a watchable friend is offered Watch", async () => {
    await renderPage();
    expect(offers(rowOf(BOB), TESTID.watch)).toBe(true);
  });

  it("B56 a friend who is not watchable is not offered Watch: idle, offline, or in a full or opted-out match", async () => {
    await renderPage();
    expect(offers(rowOf(ANN), TESTID.watch)).toBe(false);
    expect(offers(rowOf(CY), TESTID.watch)).toBe(false);
    expect(offers(rowOf(DEE), TESTID.watch)).toBe(false);
  });

  it("B56 Watch goes to /watch/<the friend's match>", async () => {
    await renderPage();
    await expectLeadsTo(must(within(rowOf(BOB)).queryByTestId(TESTID.watch), "watch"), "/watch/m-bob");
  });

  it("B56 every friend is offered Chat in the ⋯ menu, whatever their status", async () => {
    await renderPage();
    for (const friend of [ANN, BOB, CY, DEE]) {
      expect(within(rowOf(friend)).queryByTestId(TESTID.chatOpen), `${friend.username} closed`).toBeNull();
      openFriendMenu(rowOf(friend));
      expect(offers(rowOf(friend), TESTID.chatOpen), friend.username).toBe(true);
    }
  });

  it("B56 Chat opens the conversation with that friend", async () => {
    const server = await renderPage();
    expect(screen.queryByTestId(TESTID.chatInput)).toBeNull();
    pressFriendMenuItem(rowOf(CY), TESTID.chatOpen);
    expect(await screen.findByTestId(TESTID.chatInput, undefined, SLOW)).toBeInTheDocument();
    await waitFor(() => {
      expect(server.to("GET", "/api/chat/f-cy").length).toBeGreaterThan(0);
    }, SLOW);
    expect(server.to("GET", "/api/chat/f-ann")).toHaveLength(0);
  });

  it("B56 every friend is offered Remove, which deletes the friendship", async () => {
    const clock = manualClock();
    const server = await renderPage(world(), undefined, clock);
    pressFriendMenuItem(rowOf(ANN), togetherTestid.remove);
    expect(server.to("DELETE", "/api/friends/f-ann"), "R2119000: held for the undo window").toHaveLength(0);
    await act(async () => {
      await clock.advance(UNDO_WINDOW_MS);
    });
    await waitFor(() => {
      expect(server.to("DELETE", "/api/friends/f-ann")).toHaveLength(1);
    }, SLOW);
    expect(server.to("DELETE", "/api/friends/f-bob")).toHaveLength(0);
  });

  it("B56 every friend is offered Block, which posts the block", async () => {
    const server = await renderPage();
    const block = within(openFriendMenu(rowOf(CY))).getByRole("menuitem", { name: /^block/i });
    await clickConfirmed(block, () => server.to("POST", "/api/blocks").length > 0);
    await waitFor(() => {
      expect(server.to("POST", "/api/blocks")).toHaveLength(1);
    }, SLOW);
    expect(server.to("POST", "/api/blocks")[0]?.body).toEqual({ profileId: "f-cy" });
  });

  it("B56 a friend in a match (busy) or offline sends no challenge from its row", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const server = await renderPage();
    for (const friend of [BOB, CY, DEE]) {
      const control = within(rowOf(friend)).queryByTestId(TESTID.challenge);
      if (control !== null) fireEvent.click(control);
    }
    await settle({ advance: FRIENDS_POLL_MS + 1 });
    expect(server.to("GET", "/api/friends")).toHaveLength(2);
    expect(server.to("POST", "/api/challenges")).toHaveLength(0);
  });
});

describe("R2119000 removing a friend is undone, not asked", () => {
  const ANN_PATH = "/api/friends/f-ann";

  /** Remove pressed on Ann's row; the server unfriends her, or gives `answer`. */
  async function removeAnn(answer?: Reply): Promise<{ server: StubServer; tick: (ms: number) => Promise<void> }> {
    const state = world();
    const clock = manualClock();
    const server = await renderPage(
      state,
      (call) => {
        if (call.method !== "DELETE" || call.path !== ANN_PATH) return undefined;
        if (answer !== undefined) return answer;
        state.friends = state.friends.filter((friend) => friend.profileId !== ANN.profileId);
        return { status: 204 };
      },
      clock,
    );
    pressFriendMenuItem(rowOf(ANN), togetherTestid.remove);
    return {
      server,
      tick: async (ms) => {
        await act(async () => {
          await clock.advance(ms);
        });
      },
    };
  }

  function listed(): (string | null)[] {
    return rows().map((row) => row.getAttribute("data-profile-id"));
  }

  /** R3732002: in a game, then online, then offline, each by name. */
  const ALL = [BOB.profileId, DEE.profileId, ANN.profileId, CY.profileId];
  const WITHOUT_ANN = [BOB.profileId, DEE.profileId, CY.profileId];

  it("R2119000 Remove takes the friend off at once behind \"Friend removed\" and Undo, asks nothing and sends nothing", async () => {
    const { server, tick } = await removeAnn();
    expect(listed()).toEqual(WITHOUT_ANN);
    expect(screen.getByTestId(UNDO_TOAST)).toHaveTextContent(/^Friend removed\s*Undo$/);
    expect(screen.queryByRole("alertdialog")).toBeNull();
    await tick(UNDO_WINDOW_MS - 1);
    expect(server.to("DELETE", ANN_PATH)).toHaveLength(0);
  });

  it("R3059000 two quick Remove presses remove one friend", async () => {
    const { server, tick } = await removeAnn();
    await tick(UNDO_REPEAT_MS - 1);
    pressFriendMenuItem(rowOf(BOB), togetherTestid.remove);
    expect(listed()).toEqual(WITHOUT_ANN);
    expect(screen.getAllByTestId(UNDO_TOAST)).toHaveLength(1);
    expect(screen.getByTestId(UNDO_TOAST)).toHaveTextContent(/^Friend removed\s*Undo$/);
    expect(server.to("DELETE", ANN_PATH)).toHaveLength(0);
    expect(server.to("DELETE", "/api/friends/f-bob")).toHaveLength(0);

    await tick(UNDO_WINDOW_MS - UNDO_REPEAT_MS + 1);
    await waitFor(() => {
      expect(server.to("DELETE", ANN_PATH)).toHaveLength(1);
    }, SLOW);
    expect(server.to("DELETE", "/api/friends/f-bob")).toHaveLength(0);
    expect(listed()).toEqual(WITHOUT_ANN);
  });

  it("R2119000 Undo puts the friend back in their place and sends nothing", async () => {
    const { server, tick } = await removeAnn();
    fireEvent.click(screen.getByTestId(UNDO_TOAST_UNDO));
    expect(listed()).toEqual(ALL);
    expect(screen.queryByTestId(UNDO_TOAST)).toBeNull();
    await tick(UNDO_WINDOW_MS * 2);
    expect(server.to("DELETE", ANN_PATH)).toHaveLength(0);
  });

  it("R2119000 the window's end sends the unfriend exactly once", async () => {
    const { server, tick } = await removeAnn();
    const reads = server.to("GET", "/api/friends").length;
    await tick(UNDO_WINDOW_MS);
    await waitFor(() => {
      expect(server.to("DELETE", ANN_PATH)).toHaveLength(1);
    }, SLOW);
    expect(server.to("DELETE", ANN_PATH)[0]?.keepalive).toBe(false);
    await waitFor(() => {
      expect(server.to("GET", "/api/friends").length).toBeGreaterThan(reads);
    }, SLOW);
    await tick(UNDO_WINDOW_MS * 2);
    expect(server.to("DELETE", ANN_PATH)).toHaveLength(1);
    expect(listed()).toEqual(WITHOUT_ANN);
  });

  it("R2119000 pagehide sends the unfriend at once, with keepalive", async () => {
    const { server } = await removeAnn();
    act(() => {
      window.dispatchEvent(new Event("pagehide"));
    });
    await waitFor(() => {
      expect(server.to("DELETE", ANN_PATH)).toHaveLength(1);
    }, SLOW);
    expect(server.to("DELETE", ANN_PATH)[0]?.keepalive).toBe(true);
    expect(screen.queryByTestId(UNDO_TOAST)).toBeNull();
  });

  it("R2119000 a failed unfriend puts the friend back and shows the server's words", async () => {
    const { tick } = await removeAnn(refusal(404, "not_found", "That player is not your friend."));
    await tick(UNDO_WINDOW_MS);
    await waitFor(() => {
      expect(listed()).toEqual(ALL);
    }, SLOW);
    expect(screen.getByTestId(togetherTestid.error)).toHaveTextContent("That player is not your friend.");
  });
});

describe("B59 Shared with me", () => {
  // Ann shares a replay but is no friend row here, so her name on the page is the shared entry's.
  const ONLY_CY: Partial<World> = { friends: [CY] };
  /** R3732002: the last tab. */
  const shared = (state: World, special?: (call: Call) => Reply | undefined): Promise<StubServer> =>
    renderPage(state, special, undefined, "shared");

  it("B59 lists the replays friends shared under Shared with me, each naming its sharer", async () => {
    await shared(world(ONLY_CY));
    expect(await screen.findByText(/shared with me/i, undefined, SLOW)).toBeInTheDocument();
    expect((await screen.findAllByText(wholeText("Ann#2"), undefined, SLOW)).length).toBeGreaterThan(0);
  });

  it("B59 reads the list from GET /api/replays/shared", async () => {
    const server = await shared(world(ONLY_CY));
    await waitFor(() => {
      expect(server.to("GET", "/api/replays/shared").length).toBeGreaterThan(0);
    }, SLOW);
  });

  it("B59 opening a shared replay asks for that match's replay (or goes to it)", async () => {
    const server = await shared(world(ONLY_CY));
    await screen.findAllByText(wholeText("Ann#2"), undefined, SLOW);
    const open = controlNear(SHARED.sharer.username);
    const href = open.closest("a")?.getAttribute("href") ?? null;
    if (href !== null && href.includes(SHARED.matchId)) return;
    fireEvent.click(open);
    await waitFor(() => {
      const asked = server.calls.some((call) => call.method === "GET" && call.path === `/api/replays/${SHARED.matchId}`);
      const went = `${window.location.pathname}${window.location.search}`.includes(SHARED.matchId);
      expect(asked || went).toBe(true);
    }, SLOW);
  });

  it("B59 with nothing shared, no shared replay is listed and none is asked for", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const server = await shared(world({ ...ONLY_CY, shared: [] }));
    await waitFor(() => {
      expect(server.to("GET", "/api/replays/shared").length).toBeGreaterThan(0);
    }, SLOW);
    await settle({ advance: FRIENDS_POLL_MS + 1 });
    expect(server.to("GET", "/api/friends")).toHaveLength(2);
    expect(screen.queryAllByText(wholeText("Ann#2"))).toHaveLength(0);
    expect(server.calls.some((call) => call.path.startsWith("/api/replays/m-"))).toBe(false);
  });

  it("#1568 a Shared with me list that could not be read offers Try again, which reads it again and lists it", async () => {
    let reads = 0;
    const server = await shared(world(ONLY_CY), (call) => {
      if (call.method === "GET" && call.path === "/api/replays/shared") {
        reads += 1;
        if (reads === 1) return refusal(500, "internal", "The shared replays are out of reach.");
      }
      return undefined;
    });

    expect(await screen.findByText(/the shared replays are out of reach/i, undefined, SLOW)).toBeInTheDocument();
    fireEvent.click(await screen.findByTestId(TESTID.sharedRetry, undefined, SLOW));

    const row = await screen.findByTestId(TESTID.sharedRow, undefined, SLOW);
    expect(row).toHaveAttribute("data-match-id", SHARED.matchId);
    await waitFor(() => {
      expect(server.to("GET", "/api/replays/shared")).toHaveLength(2);
    }, SLOW);
  });
});

describe("B60 the page holds no lobby panel", () => {
  it("B60 R3730000 R3732002 no tab of /together shows a lobby panel: a co-op lobby is made on /play", async () => {
    for (const section of ["friends", "requests", "recent", "blocked", "shared"] as const) {
      await renderPage(world(), undefined, undefined, section);
      expect(screen.queryByTestId(lobbyTestid.panel), section).toBeNull();
      cleanup();
    }
  });
});

// the challenge dialog is a modal for the keyboard (#1569), as the card drill-down is (#1527)

describe("the challenge dialog's focus (#1569)", () => {
  /** `fireEvent.click` leaves the focus where it was, as Safari does. */
  function openChallenge(): HTMLElement {
    const challenge = within(rowOf(ANN)).getByTestId(TESTID.challenge);
    fireEvent.click(challenge);
    return challenge;
  }

  it("R3221000 opening it takes the focus to Cancel, which keeps it once the decks are read, and Escape closes it from anywhere and gives the focus back to the Challenge button", async () => {
    await renderPage();
    const challenge = openChallenge();
    expect(screen.getByTestId(TESTID.challengeClose)).toHaveFocus();
    const form = await screen.findByTestId(TESTID.challengeForm);
    expect(form).toHaveAttribute("role", "alertdialog");
    expect(form).toHaveAttribute("aria-modal", "true");
    await waitFor(() => {
      expect(screen.getByTestId(TESTID.challengeSend)).toBeEnabled();
    }, SLOW);
    expect(screen.getByTestId(TESTID.challengeClose)).toHaveFocus();

    (document.activeElement as HTMLElement | null)?.blur();
    press("Escape");
    expect(screen.queryByTestId(TESTID.challengeForm)).toBeNull();
    expect(challenge).toHaveFocus();
  });

  it("keeps Tab and Shift+Tab on its controls, the mode group one stop, and brings them back inside from the page behind", async () => {
    await renderPage();
    openChallenge();
    await screen.findByTestId(TESTID.challengeDeck, undefined, SLOW);
    const mode = screen.getByTestId(TESTID.challengeModeBo1);
    const deck = screen.getByTestId(TESTID.challengeDeck);
    const send = screen.getByTestId(TESTID.challengeSend);
    const cancel = screen.getByTestId(TESTID.challengeClose);
    // #3727: Live or Daily first.
    const live = screen.getByTestId(challengeKindTestid("live"));
    const daily = screen.getByTestId(challengeKindTestid("daily"));
    const rush = screen.getByTestId(challengeKindTestid("rush"));

    // R3221000: it opens on Cancel, before Send, so the walk goes Send, then Live, Daily, Puzzle Rush, the mode and the deck.
    await waitFor(() => {
      expect(send).toBeEnabled();
    }, SLOW);
    expect(cancel).toHaveFocus();
    press("Tab");
    expect(send).toHaveFocus();
    press("Tab");
    expect(live).toHaveFocus();
    press("Tab");
    expect(daily).toHaveFocus();
    press("Tab");
    expect(rush).toHaveFocus();
    press("Tab");
    expect(mode).toHaveFocus();
    press("Tab");
    expect(deck).toHaveFocus();
    press("Tab");
    expect(cancel).toHaveFocus();
    press("Tab", { shiftKey: true });
    expect(deck).toHaveFocus();
    press("Tab", { shiftKey: true });
    expect(mode).toHaveFocus();

    const behind = screen.getByTestId(TESTID.addInput);
    behind.focus();
    press("Tab");
    expect(live).toHaveFocus();
    behind.focus();
    press("Tab", { shiftKey: true });
    expect(send).toHaveFocus();
  });

  it("closes on a click on the scrim, never on one inside it, and on Cancel, each time giving the focus back to the Challenge button", async () => {
    await renderPage();
    const challenge = openChallenge();
    const form = await screen.findByTestId(TESTID.challengeForm);

    fireEvent.click(form);
    expect(screen.getByTestId(TESTID.challengeForm)).toBeInTheDocument();

    fireEvent.click(must(document.querySelector<HTMLElement>(".dialog-scrim"), "the scrim"));
    expect(screen.queryByTestId(TESTID.challengeForm)).toBeNull();
    expect(challenge).toHaveFocus();

    openChallenge();
    await screen.findByTestId(TESTID.challengeForm);
    expect(challenge).not.toHaveFocus();
    fireEvent.click(screen.getByTestId(TESTID.challengeClose));
    expect(screen.queryByTestId(TESTID.challengeForm)).toBeNull();
    expect(challenge).toHaveFocus();
  });

  it("a sent challenge closes it and gives the focus back to the Challenge button", async () => {
    const server = await renderPage(world(), (call) =>
      call.method === "POST" && call.path === "/api/challenges"
        ? { status: 201, body: { challengeId: "ch-1", roomCode: "ROOM01" } }
        : undefined,
    );
    const challenge = openChallenge();
    await screen.findByTestId(TESTID.challengeDeck, undefined, SLOW);
    fireEvent.click(screen.getByTestId(TESTID.challengeSend));
    await waitFor(() => {
      expect(screen.queryByTestId(TESTID.challengeForm)).toBeNull();
    }, SLOW);
    expect(challenge).toHaveFocus();
    expect(server.to("POST", "/api/challenges")).toHaveLength(1);
    stopFollowingChallenge();
  });
});

describe("R2094000 a co-op link in chat opens its lobby", () => {
  afterEach(() => {
    window.sessionStorage.clear();
    at("/together");
  });

  it("R2094000 R3730006 a chat Join opens the co-op room's lobby", async () => {
    window.sessionStorage.clear();
    at("/together");
    const origin = window.location.origin;
    await renderPage(world(), (call) =>
      call.method === "GET" && call.path === `/api/chat/${ANN.profileId}`
        ? {
            status: 200,
            body: {
              messages: [
                {
                  id: "msg-1",
                  from: ANN.profileId,
                  to: ME.profileId,
                  body: `Join my co-op game here: ${origin}/together?coop=ABC234 (room code ABC234).`,
                  createdAt: "2026-10-14T09:01:00.000Z",
                  read: true,
                },
              ],
              nextCursor: null,
            },
          }
        : undefined,
    );
    pressFriendMenuItem(rowOf(ANN), TESTID.chatOpen);
    fireEvent.click(await screen.findByTestId("chat-join", undefined, SLOW));
    await waitFor(() => {
      expect(window.location.pathname).toBe("/lobby/ABC234");
    }, SLOW);
  });
});

describe("R2615000 watching has no switch", () => {
  it("R2615000 the Watching panel says friends may always watch and how to stop one, and offers no switch", async () => {
    const server = await renderPage();
    const note = screen.getByTestId(togetherTestid.watchingNote);
    const panel = must(note.closest("section"), "the panel the note is in");
    expect(note).toHaveTextContent(
      "Your friends can always watch your online games, 5 seconds behind. To stop someone watching, remove them as a friend or block them.",
    );
    expect(within(panel).queryByRole("checkbox")).toBeNull();
    expect(within(panel).queryByRole("switch")).toBeNull();
    expect(server.calls.some((call) => call.path === "/api/settings")).toBe(false);
  });

  it("#10475 the watching note reads the shared delay, in the reader's digits", async () => {
    const restore = writeArabicDigits();
    try {
      await renderPage();
      const seconds = arabicDigits(Math.round(SPECTATE_DELAY_MS / MS_PER_SECOND));
      expect(screen.getByTestId(togetherTestid.watchingNote)).toHaveTextContent(
        `Your friends can always watch your online games, ${seconds} seconds behind. To stop someone watching, remove them as a friend or block them.`,
      );
    } finally {
      restore();
    }
  });
});

describe("R3874000 a friend's Lobby makes one lobby and opens it", () => {
  const LOBBY_CODE = "LBY234";
  const CREATE = "/api/lobbies";
  const INVITE = `/api/lobbies/${LOBBY_CODE}/invite`;

  function lobbies(invite: Reply): (call: Call) => Reply | undefined {
    return (call) => {
      if (call.method === "POST" && call.path === CREATE) return { status: 201, body: { code: LOBBY_CODE } };
      if (call.method === "POST" && call.path === INVITE) return invite;
      return undefined;
    };
  }

  afterEach(() => {
    takeInviteRefusal(LOBBY_CODE);
    at("/together");
  });

  it("R3874000 one press makes a Best of 1 lobby, invites the friend into it and opens it", async () => {
    const server = await renderPage(world(), lobbies({ status: 204 }));
    pressFriendMenuItem(rowOf(ANN), togetherTestid.lobby);
    await waitFor(() => {
      expect(window.location.pathname).toBe(`/lobby/${LOBBY_CODE}`);
    }, SLOW);
    expect(server.to("POST", CREATE).map((call) => call.body)).toEqual([{ format: "duel", mode: "bo1" }]);
    expect(server.to("POST", INVITE).map((call) => call.body)).toEqual([{ profileId: ANN.profileId }]);
    expect(takeInviteRefusal(LOBBY_CODE)).toBeNull();
    expect(screen.queryByTestId(togetherTestid.error)).toBeNull();
  });

  it("R3874000 a double press makes one lobby and sends one invite", async () => {
    const server = await renderPage(world(), lobbies({ status: 204 }));
    pressFriendMenuItem(rowOf(ANN), togetherTestid.lobby);
    expect(within(rowOf(ANN)).getByTestId(togetherTestid.challenge)).toBeDisabled();
    const again = within(openFriendMenu(rowOf(ANN))).getByTestId(togetherTestid.lobby);
    expect(again).toBeDisabled();
    fireEvent.click(again);
    await waitFor(() => {
      expect(window.location.pathname).toBe(`/lobby/${LOBBY_CODE}`);
    }, SLOW);
    await settle();
    expect(server.to("POST", CREATE)).toHaveLength(1);
    expect(server.to("POST", INVITE)).toHaveLength(1);
  });

  it("R3874000 a refused invite still opens the lobby made, its refusal held for that lobby's screen", async () => {
    const message = "too many invites; try again later";
    const server = await renderPage(world(), lobbies(refusal(429, "rate_limited", message)));
    pressFriendMenuItem(rowOf(ANN), togetherTestid.lobby);
    await waitFor(() => {
      expect(window.location.pathname).toBe(`/lobby/${LOBBY_CODE}`);
    }, SLOW);
    expect(server.to("POST", CREATE)).toHaveLength(1);
    expect(server.to("POST", INVITE)).toHaveLength(1);
    expect(screen.queryByTestId(togetherTestid.error)).toBeNull();
    expect(takeInviteRefusal("OTHER2")).toBeNull();
    expect(takeInviteRefusal(LOBBY_CODE)).toBe(message);
    expect(takeInviteRefusal(LOBBY_CODE)).toBeNull();
  });

  it("R3874000 a refused create opens nothing and says why on the page", async () => {
    const message = "you have too many lobbies open; close one or let one expire";
    const server = await renderPage(world(), (call) =>
      call.method === "POST" && call.path === CREATE ? refusal(409, "conflict", message) : undefined,
    );
    pressFriendMenuItem(rowOf(ANN), togetherTestid.lobby);
    expect(await screen.findByTestId(togetherTestid.error, undefined, SLOW)).toHaveTextContent(message);
    expect(window.location.pathname).toBe("/together");
    expect(server.to("POST", INVITE)).toHaveLength(0);
    await waitFor(() => {
      openFriendMenu(rowOf(ANN));
      expect(offers(rowOf(ANN), togetherTestid.lobby)).toBe(true);
    }, SLOW);
  });
});

describe("R768000 leaving a shared replay returns to Shared with me as it was", () => {
  const ONLY_CY: Partial<World> = { friends: [CY] };
  const LATER: SharedReplay = { ...SHARED, matchId: "m-shared-2" };

  const panels = (): HTMLElement =>
    must(screen.getByTestId(togetherTestid.root).querySelector<HTMLElement>(".together-panels"), "the panels box");

  function replayReads(server: StubServer): number {
    return server.to("GET", `/api/replays/${SHARED.matchId}`).length;
  }

  it("R768000 R2125000 closing a shared replay shows the list at once where it was, with no skeleton", async () => {
    at("/together?section=shared");
    signIn("tok-together");
    let reads = 0;
    let answer: (reply: Reply) => void = () => {};
    serve(world(ONLY_CY), (call) => {
      if (call.method !== "GET" || call.path !== "/api/replays/shared") return undefined;
      reads += 1;
      if (reads === 1) return undefined;
      return new Promise<Reply>((resolve) => {
        answer = resolve;
      });
    });
    render(<TogetherRoute />);
    await screen.findByTestId(TESTID.sharedRow, undefined, SLOW);
    panels().scrollTop = 300;
    fireEvent.click(screen.getByTestId(togetherTestid.sharedOpen));
    fireEvent.click(await screen.findByTestId("replay-back", undefined, SLOW));

    expect(screen.getByTestId(TESTID.sharedRow)).toHaveAttribute("data-match-id", SHARED.matchId);
    expect(screen.queryByTestId(skeletonTestid.root)).toBeNull();
    expect(panels().scrollTop).toBe(300);

    await waitFor(() => expect(reads).toBe(2), SLOW);
    act(() => {
      answer({ status: 200, body: { shared: [LATER, SHARED] } });
    });
    await waitFor(() => expect(screen.getAllByTestId(TESTID.sharedRow)).toHaveLength(2), SLOW);
  });

  it("R3729002 a replay a link opened stays closed on the way back, with the list already kept", async () => {
    at(`/together?section=shared&replay=${SHARED.matchId}`);
    signIn("tok-together");
    const server = serve(world(ONLY_CY));
    render(<TogetherRoute />);
    fireEvent.click(await screen.findByTestId("replay-back", undefined, SLOW));
    expect(screen.getByTestId(TESTID.sharedRow)).toBeInTheDocument();
    await settle({ macrotasks: 3 });
    expect(screen.queryByTestId("replay-back")).toBeNull();
    expect(replayReads(server)).toBe(1);

    act(() => {
      navigate(sharedWithMePath(SHARED.matchId));
    });
    await screen.findByTestId("replay-back", undefined, SLOW);
    await pressBack();
    expect(screen.getByTestId(TESTID.sharedRow)).toBeInTheDocument();
    await settle({ macrotasks: 3 });
    expect(screen.queryByTestId("replay-back")).toBeNull();
    expect(replayReads(server)).toBe(2);
  });

  it("R2125000 another account never sees the kept shared list", async () => {
    at("/together?section=shared");
    signIn("tok-together");
    serve(world(ONLY_CY));
    render(<TogetherRoute />);
    await screen.findByTestId(TESTID.sharedRow, undefined, SLOW);
    cleanup();

    signIn("tok-other");
    serve(world({ ...ONLY_CY, shared: [] }));
    render(<TogetherRoute />);
    expectSkeleton(screen.getByText("Loading…"), "rows");
    expect(screen.queryByTestId(TESTID.sharedRow)).toBeNull();
    await waitFor(() => expect(screen.queryByTestId(skeletonTestid.root)).toBeNull(), SLOW);
  });
});

describe("R3729002 ?replay= opens a shared replay", () => {
  const ONLY_CY: Partial<World> = { friends: [CY] };

  /** The replay steps the page asked for: the match's replay is read, 404 here, so the player's view is its failure and Back. */
  function replayReads(server: StubServer, matchId: string): number {
    return server.calls.filter((call) => call.method === "GET" && call.path === `/api/replays/${matchId}`).length;
  }

  it("R3729002 the path names the replay: sharedWithMePath() is the list, sharedWithMePath(id) the list with that replay to open", () => {
    expect(sharedWithMePath()).toBe("/together?section=shared");
    expect(sharedWithMePath("m-shared-1")).toBe("/together?section=shared&replay=m-shared-1");
    expect(sharedWithMePath("a b&c")).toBe("/together?section=shared&replay=a%20b%26c");
  });

  it("R3729002 ?replay= opens the shared replay it names once the list is read, and asks for it once", async () => {
    at(`/together?section=shared&replay=${SHARED.matchId}`);
    signIn("tok-together");
    const server = serve(world(ONLY_CY));
    render(<TogetherRoute />);
    await waitFor(() => {
      expect(replayReads(server, SHARED.matchId)).toBe(1);
    }, SLOW);
    expect(screen.queryByTestId(togetherTestid.root)).toBeNull();
    expect(await screen.findByTestId("replay-back", undefined, SLOW)).toBeInTheDocument();
    await settle({ macrotasks: 3 });
    expect(replayReads(server, SHARED.matchId)).toBe(1);
  });

  it("R3729002 leaving the replay clears the link, so the page shows again and a second Watch for it opens it again", async () => {
    at(`/together?section=shared&replay=${SHARED.matchId}`);
    signIn("tok-together");
    const server = serve(world(ONLY_CY));
    render(<TogetherRoute />);
    fireEvent.click(await screen.findByTestId("replay-back", undefined, SLOW));
    expect(await screen.findByTestId(togetherTestid.root, undefined, SLOW)).toBeInTheDocument();
    expect(window.location.search).toBe("?section=shared");
    expect(replayReads(server, SHARED.matchId)).toBe(1);

    act(() => {
      navigate(sharedWithMePath(SHARED.matchId));
    });
    await waitFor(() => {
      expect(replayReads(server, SHARED.matchId)).toBe(2);
    }, SLOW);
  });

  it("R4619000 one Back on a shared replay opened by Watch returns to Shared with me; the next leaves", async () => {
    at("/play");
    window.history.pushState(null, "", sharedWithMePath());
    signIn("tok-together");
    serve(world(ONLY_CY));
    render(<TogetherRoute />);
    fireEvent.click(await screen.findByTestId(togetherTestid.sharedOpen, undefined, SLOW));
    await screen.findByTestId("replay-back", undefined, SLOW);

    await pressBack();
    expect(await screen.findByTestId(TESTID.sharedRow, undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByTestId("replay-back")).toBeNull();
    expect(window.location.search).toBe("?section=shared");

    await pressBack();
    expect(window.location.pathname).toBe("/play");
  });

  it("R4619000 one Back on a replay a link opened returns to Shared with me, and the next to the page before the link", async () => {
    at("/play");
    window.history.pushState(null, "", sharedWithMePath(SHARED.matchId));
    signIn("tok-together");
    serve(world(ONLY_CY));
    render(<TogetherRoute />);
    await screen.findByTestId("replay-back", undefined, SLOW);

    await pressBack();
    expect(await screen.findByTestId(togetherTestid.root, undefined, SLOW)).toBeInTheDocument();
    expect(window.location.pathname).toBe("/together");
    expect(window.location.search).toBe("?section=shared");

    await pressBack();
    expect(window.location.pathname).toBe("/play");
  });

  it("R3729002 a link to a replay already on the page opens it too (the inbox's Watch from Play together)", async () => {
    at("/together?section=shared");
    signIn("tok-together");
    const server = serve(world(ONLY_CY));
    render(<TogetherRoute />);
    await screen.findByTestId(TESTID.sharedRow, undefined, SLOW);
    expect(replayReads(server, SHARED.matchId)).toBe(0);
    act(() => {
      navigate(sharedWithMePath(SHARED.matchId));
    });
    await waitFor(() => {
      expect(replayReads(server, SHARED.matchId)).toBe(1);
    }, SLOW);
  });

  it("R3729002 a link naming a match the list does not hold opens nothing", async () => {
    at("/together?section=shared&replay=m-not-shared");
    signIn("tok-together");
    const server = serve(world(ONLY_CY));
    render(<TogetherRoute />);
    await screen.findByTestId(TESTID.sharedRow, undefined, SLOW);
    await settle({ macrotasks: 3 });
    expect(screen.getByTestId(togetherTestid.root)).toBeInTheDocument();
    expect(server.calls.some((call) => call.path.startsWith("/api/replays/m-"))).toBe(false);
  });
});

describe("R9099000 a replay shared while Shared with me is open", () => {
  const ONLY_CY: Partial<World> = { friends: [CY] };
  const LATER: SharedReplay = { ...SHARED, matchId: "m-shared-2", createdAt: "2026-10-15T08:00:00.000Z" };

  function listReads(server: StubServer): number {
    return server.to("GET", "/api/replays/shared").length;
  }

  function replayReads(server: StubServer, matchId: string): number {
    return server.to("GET", `/api/replays/${matchId}`).length;
  }

  function rowIds(): (string | null)[] {
    return screen.queryAllByTestId(TESTID.sharedRow).map((row) => row.getAttribute("data-match-id"));
  }

  /** The tab open on its list, the list read; `special` answers ahead of `state`. */
  async function openTab(state: World, special?: Handler): Promise<StubServer> {
    at("/together?section=shared");
    signIn("tok-together");
    const server = serve(state, special);
    render(<TogetherRoute />);
    await screen.findByTestId(TESTID.sharedRow, undefined, SLOW);
    await settle({ macrotasks: 3 });
    expect(listReads(server)).toBe(1);
    return server;
  }

  function watch(matchId: string | undefined): void {
    act(() => {
      navigate(sharedWithMePath(matchId));
    });
  }

  it("R9099000 a replay shared after the list was read opens when the address names it", async () => {
    const state = world(ONLY_CY);
    const server = await openTab(state);
    state.shared = [LATER, SHARED];

    watch(LATER.matchId);
    expect(await screen.findByTestId("replay-back", undefined, SLOW)).toBeInTheDocument();
    await settle({ macrotasks: 3 });
    expect(listReads(server)).toBe(2);
    expect(replayReads(server, LATER.matchId)).toBe(1);
  });

  it("R9099000 a replayShared push adds the row without a press, the list drawn meanwhile", async () => {
    const fake = fakeSockets();
    setSocialSocketFactory(fake.factory);
    try {
      let answer: ((reply: Reply) => void) | undefined;
      let held = false;
      const server = await openTab(world(ONLY_CY), (call) => {
        if (!held || call.path !== "/api/replays/shared") return undefined;
        return new Promise<Reply>((resolve) => {
          answer = resolve;
        });
      });
      await waitFor(() => {
        expect(fake.sockets.length).toBeGreaterThan(0);
      }, SLOW);
      const socket = must(fake.sockets.at(-1), "the tab's social socket");
      socket.open();
      await settle({ macrotasks: 3 });
      const before = listReads(server);
      const notify = (kind: "replayShared" | "friendAccepted", subject: string): void => {
        act(() => {
          socket.deliver({
            type: "notification",
            notification: { id: 1, kind, actor: ANN, subject, payload: {}, createdAt: Date.parse(SINCE), read: false },
          });
        });
      };

      held = true;
      notify("friendAccepted", ANN.profileId);
      await settle({ macrotasks: 3 });
      expect(listReads(server)).toBe(before);

      notify("replayShared", LATER.matchId);
      await waitFor(() => {
        expect(listReads(server)).toBe(before + 1);
      }, SLOW);
      expect(rowIds()).toEqual([SHARED.matchId]);
      expect(screen.queryByTestId(skeletonTestid.root)).toBeNull();

      act(() => {
        must(answer, "the held list read")({ status: 200, body: { shared: [LATER, SHARED] } });
      });
      await waitFor(() => {
        expect(rowIds()).toEqual([LATER.matchId, SHARED.matchId]);
      }, SLOW);
      expect(screen.queryByTestId("replay-back")).toBeNull();
      expect(replayReads(server, LATER.matchId)).toBe(0);
    } finally {
      setSocialSocketFactory(null);
    }
  });

  it("R9099000 a match the fresh list lacks opens nothing and costs one extra read", async () => {
    const server = await openTab(world(ONLY_CY));

    watch("m-not-shared");
    await waitFor(() => {
      expect(listReads(server)).toBe(2);
    }, SLOW);
    await settle({ macrotasks: 5 });
    expect(listReads(server)).toBe(2);
    expect(screen.getByTestId(togetherTestid.root)).toBeInTheDocument();
    expect(replayReads(server, "m-not-shared")).toBe(0);

    watch(undefined);
    watch("m-not-shared");
    await waitFor(() => {
      expect(listReads(server)).toBe(3);
    }, SLOW);
    await settle({ macrotasks: 5 });
    expect(listReads(server)).toBe(3);
    expect(replayReads(server, "m-not-shared")).toBe(0);
  });

  it("R9099000 a link opened on a fresh page reads the list once, held or not", async () => {
    at("/together?section=shared&replay=m-not-shared");
    signIn("tok-together");
    const server = serve(world(ONLY_CY));
    render(<TogetherRoute />);
    await screen.findByTestId(TESTID.sharedRow, undefined, SLOW);
    await settle({ macrotasks: 5 });
    expect(listReads(server)).toBe(1);
    cleanup();

    render(<TogetherRoute />);
    expect(screen.getByTestId(TESTID.sharedRow)).toBeInTheDocument();
    await settle({ macrotasks: 5 });
    expect(listReads(server)).toBe(2);
    expect(replayReads(server, "m-not-shared")).toBe(0);
  });

  it("R9099000 a replay already in the list opens with no extra read first", async () => {
    let held = false;
    const server = await openTab(world(ONLY_CY), (call) =>
      held && call.path === "/api/replays/shared" ? new Promise<Reply>(() => undefined) : undefined,
    );

    held = true;
    watch(SHARED.matchId);
    expect(await screen.findByTestId("replay-back", undefined, SLOW)).toBeInTheDocument();
    expect(replayReads(server, SHARED.matchId)).toBe(1);
    expect(listReads(server)).toBe(1);
  });
});

describe("R5659000 an answer on the Friends page takes its toast away", () => {
  let heard: [string, string][] = [];
  let stopHearing: () => void = () => undefined;
  beforeEach(() => {
    heard = [];
    stopHearing = onNotificationGonePush((kind, subject) => {
      heard.push([kind, subject]);
    });
  });
  afterEach(() => {
    stopHearing();
  });

  const SECOND: FriendRequest = { requestId: "rq-in-2", from: { profileId: "p-hal", username: "Hal#9" }, to: ME, createdAt: "2026-10-14T09:02:00.000Z" };

  async function requestRow(id: string): Promise<HTMLElement> {
    await waitFor(() => {
      expect(screen.getAllByTestId(togetherTestid.requestRow).some((each) => each.getAttribute("data-request-id") === id)).toBe(true);
    }, SLOW);
    return must(
      screen.getAllByTestId(togetherTestid.requestRow).find((each) => each.getAttribute("data-request-id") === id),
      `the request ${id}`,
    );
  }

  async function answersBoth(section: FriendsSection): Promise<void> {
    await renderPage(world({ incoming: [INCOMING, SECOND] }), undefined, undefined, section);
    fireEvent.click(within(await requestRow("rq-in")).getByTestId(togetherTestid.requestAccept));
    await waitFor(() => {
      expect(heard).toEqual([["friendRequest", "rq-in"]]);
    }, SLOW);

    await waitFor(async () => {
      expect(within(await requestRow("rq-in-2")).getByTestId(togetherTestid.requestDecline)).toBeEnabled();
    }, SLOW);
    fireEvent.click(within(await requestRow("rq-in-2")).getByTestId(togetherTestid.requestDecline));
    await waitFor(() => {
      expect(heard).toEqual([
        ["friendRequest", "rq-in"],
        ["friendRequest", "rq-in-2"],
      ]);
    }, SLOW);
  }

  it("R5659000 on the Friends tab, Accept and Decline each say which request was answered", async () => {
    await answersBoth("friends");
  });

  it("R5659000 on the Requests tab, Accept and Decline each say which request was answered", async () => {
    await answersBoth("requests");
  });

  it("R5659000 a refused Accept or Decline on the Requests tab says nothing was answered", async () => {
    const server = await renderPage(
      world(),
      (call) =>
        call.method === "POST" && /^\/api\/friends\/requests\/[^/]+\/(accept|decline)$/.test(call.path)
          ? refusal(409, "request_gone", "That request is no longer open.")
          : undefined,
      undefined,
      "requests",
    );
    fireEvent.click(within(await requestRow("rq-in")).getByTestId(togetherTestid.requestAccept));
    expect(await screen.findByTestId(togetherTestid.error, undefined, SLOW)).toHaveTextContent("That request is no longer open.");

    await waitFor(async () => {
      expect(within(await requestRow("rq-in")).getByTestId(togetherTestid.requestDecline)).toBeEnabled();
    }, SLOW);
    fireEvent.click(within(await requestRow("rq-in")).getByTestId(togetherTestid.requestDecline));
    await waitFor(() => {
      expect(server.to("POST", "/api/friends/requests/rq-in/decline")).toHaveLength(1);
    }, SLOW);
    await waitFor(async () => {
      expect(within(await requestRow("rq-in")).getByTestId(togetherTestid.requestDecline)).toBeEnabled();
    }, SLOW);
    await settle();
    expect(heard).toEqual([]);
  });
});

describe("R9144000 a shared replay that opens takes its notice", () => {
  it("R9144000 opening a shared replay answers its notice, and a replay that fails to load does not", async () => {
    const heard: [string, string][] = [];
    const stop = onNotificationGonePush((kind, id) => {
      heard.push([kind, id]);
    });
    onTestFinished(stop);
    let broken = true;
    at("/together?section=shared");
    signIn("tok-together");
    const steps = foldedReplaySteps();
    const server = serve(world({ friends: [CY] }), (call) => {
      if (call.method !== "GET" || call.path !== `/api/replays/${SHARED.matchId}`) return undefined;
      if (broken) return refusal(500, "internal", "The replay is out of reach.");
      const from = Number(call.query.get("from") ?? "0");
      const count = Number(call.query.get("count") ?? "1");
      return { status: 200, body: { matchId: SHARED.matchId, from, steps: steps.slice(from, from + count), total: steps.length } };
    });
    render(<TogetherRoute />);
    fireEvent.click(await screen.findByTestId(togetherTestid.sharedOpen, undefined, SLOW));
    const retry = await screen.findByTestId(replayTestid.retry, undefined, SLOW);
    expect(server.calls.some((call) => call.path === `/api/replays/${SHARED.matchId}`)).toBe(true);
    expect(heard).toEqual([]);

    broken = false;
    fireEvent.click(retry);
    await screen.findByTestId(replayTestid.player, undefined, SLOW);
    expect(heard).toEqual([["replayShared", SHARED.matchId]]);
  });
});
