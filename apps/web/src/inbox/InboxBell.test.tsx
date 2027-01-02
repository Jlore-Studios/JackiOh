// R3729002: the inbox's bell and panel. The server is a stubbed `fetch` (`test/stubServer.ts`) and the shell's
// toast is rendered beside the bell, as `main.tsx` mounts it: it is the one social poll the bell reads
// (`together/socialPoll.ts`). Each answer in the panel calls its own route and reads the lists again; a
// refusal shows in the server's words. R5659000: with the notification toast mounted too and a fake social socket,
// an answer in the panel takes the toast of that request or challenge away.

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { DailyGameSummary, DailyInvite, DailyList } from "../net/daily.ts";
import type { FeedNotification } from "../net/notifications.ts";
import type { Challenge, FriendRequest, PlayerRef, SharedReplay } from "../net/social.ts";
import { readSession } from "../net/session.ts";
import { forgetRoomLink } from "../net/roomLink.ts";
import { fakeSockets, type FakeSocket } from "../test/fakeSocket.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { settle } from "../test/settle.ts";
import { at, meBody, must, refusal, signIn, stubServer, type Call, type Reply, type StubServer } from "../test/stubServer.ts";
import { ChallengeToast } from "../together/ChallengeToast.tsx";
import { CHALLENGE_CHOICE_KEY } from "../together/challengeChoice.ts";
import { SOCIAL_POLL_MS } from "../together/config.ts";
import { setSocialSocketFactory } from "../together/socialSocket.ts";
import { challengeToastTestid } from "../together/testids.ts";
import { INBOX_MIN_GAP_MS, INBOX_POLL_MS, INBOX_SEEN_KEY } from "./config.ts";
import { resetFeedForTests } from "./feed.ts";
import { forgetInvites, noteInvite } from "./invites.ts";
import { InboxBell } from "./InboxBell.tsx";
import { inboxPanelChunk, resetInboxPanelPrefetchForTests } from "./inboxPanelChunk.ts";
import { NotificationToast } from "./NotificationToast.tsx";
import { replayKey } from "./order.ts";
import { resetInboxForTests } from "./store.ts";
import { inboxTestid } from "./testids.ts";

// #9059: the panel is a lazy chunk; warm it once, so opening the inbox draws it at once.
await inboxPanelChunk.load();

const SOON = { timeout: 8_000 } as const;
const TEST_MS = 15_000;

const ME: PlayerRef = { profileId: "profile-1", username: "Me#1" };
const ANN: PlayerRef = { profileId: "f-ann", username: "Ann#2" };
const BOB: PlayerRef = { profileId: "f-bob", username: "Bob#3" };

const JOINED_MATCH = "m-9";

function challenge(challengeId: string, over: Partial<Challenge> = {}): Challenge {
  return {
    challengeId,
    from: ANN,
    to: ME,
    roomCode: `HJK${challengeId.slice(-1)}34`,
    mode: "random",
    expiresAt: new Date(Date.now() + 90_000).toISOString(),
    ...over,
  };
}

/** A day and six hours and a half, so the move's time left reads "1 d 6 h left" for a while whatever the test's pace. */
const DAILY_LEFT_MS = (24 + 6) * 60 * 60 * 1000 + 30 * 60 * 1000;

const REQUEST: FriendRequest = { requestId: "rq-1", from: BOB, to: ME, createdAt: "2026-10-14T09:00:00.000Z" };

const SHARED: SharedReplay = {
  matchId: "m-shared-1",
  sharer: ANN,
  createdAt: "2026-10-14T08:00:00.000Z",
  endedAt: "2026-10-14T07:50:00.000Z",
};

function game(matchId: string, over: Partial<DailyGameSummary> = {}): DailyGameSummary {
  return {
    matchId,
    mode: "bo1",
    perMoveDays: 3,
    seat: "p1",
    opponent: BOB,
    portraits: { me: "vanilla", them: "gary" },
    turn: 4,
    life: { me: 30, them: 22 },
    hasMove: true,
    theirMove: false,
    deadline: Date.now() + DAILY_LEFT_MS,
    over: false,
    result: null,
    endedAt: null,
    createdAt: Date.now() - 1000,
    ...over,
  };
}

function dailyChallenge(id: string): DailyInvite {
  return { id, kind: "challenge", from: ANN, to: ME, mode: "random", perMoveDays: 3, expiresAt: Date.now() + 60 * 60 * 1000, createdAt: Date.now() - 1000 };
}

type World = {
  incoming: Challenge[];
  requests: FriendRequest[];
  shared: SharedReplay[];
  daily: DailyList | null;
  dailyWaiting: number;
};

function world(over: Partial<World> = {}): World {
  return { incoming: [], requests: [], shared: [], daily: { games: [], challenges: { incoming: [], outgoing: [] }, seeks: [], waiting: 0 }, dailyWaiting: 0, ...over };
}

const DECK = { catalogVersion: "v1", portrait: null, createdAt: 0, updatedAt: 0, cards: [] };
const DECKS = {
  catalogVersion: "v1",
  decks: [
    { ...DECK, id: "d-aggro", name: "Aggro" },
    { ...DECK, id: "d-control", name: "Control" },
  ],
  trios: [],
  limits: { decks: 20, trios: 10, nameLength: 40 },
};

function serve(state: World, special?: (call: Call) => Reply | Promise<Reply> | undefined): StubServer {
  return stubServer((call) => {
    const answer = special?.(call);
    if (answer !== undefined) return answer;
    const { method, path } = call;
    if (path === "/api/auth/me") return { status: 200, body: meBody({ profile: { id: ME.profileId, status: "active" }, email: "me@example.test" }) };
    if (method === "GET" && path === "/api/social") {
      return { status: 200, body: { incoming: state.incoming, outgoing: [], unread: {}, dailyWaiting: state.dailyWaiting } };
    }
    if (method === "GET" && path === "/api/friends") return { status: 200, body: { friends: [], incoming: state.requests, outgoing: [], blocked: [] } };
    if (method === "GET" && path === "/api/replays/shared") return { status: 200, body: { shared: state.shared } };
    if (method === "GET" && path === "/api/daily") return state.daily === null ? refusal(500, "internal", "The daily games are out of reach.") : { status: 200, body: state.daily };
    // R4039001: opening the panel reads the notification feed (its Recent section), here empty.
    if (method === "GET" && path === "/api/notifications") return { status: 200, body: { notifications: [], nextBefore: null, unread: 0 } };
    if (method === "POST" && path === "/api/notifications/read") return { status: 200, body: { unread: 0 } };
    if (method === "GET" && path === "/api/decks") return { status: 200, body: DECKS };
    if (method === "GET" && path === "/api/duos/live") return { status: 200, body: { matchId: null } };
    if (method === "POST" && path === "/api/presence") return { status: 204 };
    if (method === "POST" && /^\/api\/rooms\/[^/]+\/join$/.test(path)) {
      const code = path.split("/")[3] ?? "";
      return { status: 200, body: { matchId: JOINED_MATCH, seriesId: null, code, seat: "p2", mode: (call.body as { mode?: string } | undefined)?.mode ?? "bo1" } };
    }
    if (method === "POST" && /^\/api\/challenges\/[^/]+\/decline$/.test(path)) {
      state.incoming = state.incoming.filter((each) => !path.includes(each.challengeId));
      return { status: 204 };
    }
    if (method === "POST" && /^\/api\/friends\/requests\/[^/]+\/(accept|decline)$/.test(path)) {
      state.requests = state.requests.filter((each) => !path.includes(each.requestId));
      return path.endsWith("/accept")
        ? { status: 200, body: { friend: { ...BOB, status: "online", matchId: null, watchable: false, since: "2026-10-14T09:05:00.000Z" } } }
        : { status: 204 };
    }
    if (method === "POST" && /^\/api\/daily\/challenges\/[^/]+\/decline$/.test(path)) {
      if (state.daily !== null) state.daily = { ...state.daily, challenges: { incoming: [], outgoing: [] } };
      return { status: 204 };
    }
    return undefined;
  });
}

function shell(): void {
  render(
    <>
      <ChallengeToast />
      <InboxBell />
    </>,
  );
}

async function bell(): Promise<HTMLElement> {
  return screen.findByTestId(inboxTestid.bell, undefined, SOON);
}

async function openPanel(): Promise<HTMLElement> {
  fireEvent.click(await bell());
  return screen.findByTestId(inboxTestid.panel, undefined, SOON);
}

function row(panel: HTMLElement, kind: string): HTMLElement {
  const found = panel.querySelector<HTMLElement>(`[data-testid="${inboxTestid.item}"][data-kind="${kind}"]`);
  if (found === null) throw new Error(`no ${kind} row`);
  return found;
}

function kinds(panel: HTMLElement): (string | null)[] {
  return within(panel)
    .queryAllByTestId(inboxTestid.item)
    .map((each) => each.getAttribute("data-kind"));
}

function reads(server: StubServer, path: string): number {
  return server.to("GET", path).length;
}

beforeEach(() => {
  window.localStorage.clear();
  forgetRoomLink();
  resetInboxForTests();
  resetFeedForTests();
  resetInboxPanelPrefetchForTests();
  at("/collection");
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  forgetInvites();
  forgetRoomLink();
  window.localStorage.clear();
});

describe("R3729002 the bell", () => {
  it(
    "R3729002 it shows once the first social read is in, with no badge when nothing waits",
    async () => {
      signIn("tok-inbox");
      serve(world());
      shell();
      expect(screen.queryByTestId(inboxTestid.bell)).toBeNull();
      const button = await bell();
      expect(button).toHaveAccessibleName("Inbox");
      expect(button).toHaveClass("top-bar-button", "top-bar-button--round");
      expect(screen.queryByTestId(inboxTestid.badge)).toBeNull();
    },
    TEST_MS,
  );

  it(
    "#6844 the badge and the bell's name write the count in the reader's digits",
    async () => {
      const restore = writeArabicDigits();
      try {
        signIn("tok-inbox");
        serve(world({ dailyWaiting: 2, daily: null }));
        shell();
        expect(await screen.findByTestId(inboxTestid.badge, undefined, SOON)).toHaveTextContent(arabicDigits(2));
        expect(await bell()).toHaveAccessibleName(`Inbox, ${arabicDigits(2)} waiting for you`);
      } finally {
        restore();
      }
    },
    TEST_MS,
  );

  it(
    "R3729002 the badge is the social read's dailyWaiting until the daily list has been read",
    async () => {
      signIn("tok-inbox");
      serve(world({ dailyWaiting: 2, daily: null }));
      shell();
      const badge = await screen.findByTestId(inboxTestid.badge, undefined, SOON);
      expect(badge).toHaveTextContent("2");
      expect(await bell()).toHaveAccessibleName("Inbox, 2 waiting for you");

      // The list in, the games on the player's move are items of their own and the count is theirs, not counted twice.
      cleanup();
      resetInboxForTests();
      serve(world({ dailyWaiting: 5, daily: { games: [game("g-1")], challenges: { incoming: [], outgoing: [] }, seeks: [], waiting: 5 } }));
      shell();
      await waitFor(() => {
        expect(screen.getByTestId(inboxTestid.badge)).toHaveTextContent("1");
      }, SOON);
    },
    TEST_MS,
  );

  it(
    "R3729002 the badge counts the challenge, the request and the replay, and opening the panel marks the replay seen",
    async () => {
      signIn("tok-inbox");
      serve(world({ incoming: [challenge("ch-1")], requests: [REQUEST], shared: [SHARED] }));
      shell();
      await waitFor(() => {
        expect(screen.getByTestId(inboxTestid.badge)).toHaveTextContent("3");
      }, SOON);
      expect(await bell()).toHaveAccessibleName("Inbox, 3 waiting for you");

      const panel = await openPanel();
      expect(kinds(panel)).toEqual(["challenge", "request", "replay"]);
      await waitFor(() => {
        expect(screen.getByTestId(inboxTestid.badge)).toHaveTextContent("2");
      }, SOON);
      expect(JSON.parse(window.localStorage.getItem(INBOX_SEEN_KEY) ?? "[]")).toEqual([replayKey(SHARED)]);

      cleanup();
      resetInboxForTests();
      shell();
      await waitFor(() => {
        expect(screen.getByTestId(inboxTestid.badge)).toHaveTextContent("2");
      }, SOON);
    },
    TEST_MS,
  );

  it(
    "R3729002 it is hidden when signed out, and when the server refuses the session",
    async () => {
      const server = serve(world({ incoming: [challenge("ch-1")] }));
      shell();
      await settle({ macrotasks: 5 });
      expect(readSession()).toBeNull();
      expect(screen.queryByTestId(inboxTestid.bell)).toBeNull();
      expect(reads(server, "/api/daily")).toBe(0);
      expect(reads(server, "/api/friends")).toBe(0);
      expect(reads(server, "/api/replays/shared")).toBe(0);
      cleanup();

      signIn("tok-inbox");
      serve(world(), (call) => (call.path === "/api/social" ? refusal(403, "forbidden", "Not an active account.") : undefined));
      shell();
      await settle({ macrotasks: 5 });
      expect(screen.queryByTestId(inboxTestid.bell)).toBeNull();
    },
    TEST_MS,
  );

  it(
    "R3729002 nothing waiting shows the empty state",
    async () => {
      signIn("tok-inbox");
      serve(world());
      shell();
      const panel = await openPanel();
      expect(await within(panel).findByTestId(inboxTestid.empty, undefined, SOON)).toHaveTextContent("Nothing is waiting for you.");
      expect(within(panel).queryByTestId(inboxTestid.item)).toBeNull();
    },
    TEST_MS,
  );

  it(
    "R3729002 the panel is the bell's dialog; Escape closes it and the focus returns to the bell",
    async () => {
      signIn("tok-inbox");
      serve(world());
      shell();
      const button = await bell();
      const panel = await openPanel();
      expect(panel).toHaveAttribute("role", "dialog");
      expect(button).toHaveAttribute("aria-expanded", "true");
      expect(button).toHaveAttribute("aria-controls", panel.id);
      expect(panel).toContainElement(document.activeElement as HTMLElement);
      (document.activeElement as HTMLElement | null)?.blur();
      fireEvent.keyDown(document.body, { key: "Escape" });
      await waitFor(() => {
        expect(screen.queryByTestId(inboxTestid.panel)).toBeNull();
      }, SOON);
      expect(button).toHaveFocus();
      expect(button).toHaveAttribute("aria-expanded", "false");
    },
    TEST_MS,
  );
});

describe("#9059 the bell fetches the panel's code ahead", () => {
  it(
    "#9059 hovering, focusing or touching the bell starts the panel's download once",
    async () => {
      signIn("tok-inbox");
      serve(world());
      shell();
      const button = await bell();
      const load = vi.spyOn(inboxPanelChunk, "load");
      const interests = [
        (): boolean => fireEvent.pointerEnter(button),
        (): boolean => fireEvent.focus(button),
        (): boolean => fireEvent.touchStart(button),
      ];
      for (const interest of interests) {
        resetInboxPanelPrefetchForTests();
        load.mockClear();
        interest();
        expect(load).toHaveBeenCalledTimes(1);
      }
      resetInboxPanelPrefetchForTests();
      load.mockClear();
      for (const interest of interests) interest();
      expect(load).toHaveBeenCalledTimes(1);
      expect(screen.queryByTestId(inboxTestid.panel)).toBeNull();
    },
    TEST_MS,
  );
});

describe("R3729002 a live challenge in the inbox", () => {
  it(
    "R3729002 it shows who and what, and the time left, ticking",
    async () => {
      signIn("tok-inbox");
      serve(world({ incoming: [challenge("ch-1", { mode: "bo3" })] }));
      shell();
      const panel = await openPanel();
      const line = row(panel, "challenge");
      expect(line).toHaveAttribute("data-key", "challenge:ch-1");
      expect(line).toHaveTextContent("Ann#2 challenges you to Conquest.");
      const left = within(line).getByTestId(inboxTestid.left);
      expect(left.textContent).toMatch(/^1:\d\d left$/);
      const before = left.textContent;
      await waitFor(() => {
        expect(within(row(panel, "challenge")).getByTestId(inboxTestid.left).textContent).not.toBe(before);
      }, SOON);
    },
    TEST_MS,
  );

  it(
    "R3729002 Later on the toast leaves the challenge here; Accept joins with the mode alone and goes to the game",
    async () => {
      signIn("tok-inbox");
      const server = serve(world({ incoming: [challenge("ch-1")] }));
      shell();
      fireEvent.click(await screen.findByTestId(challengeToastTestid.later, undefined, SOON));
      expect(screen.queryAllByTestId(challengeToastTestid.toast)).toHaveLength(0);

      const panel = await openPanel();
      const before = reads(server, "/api/daily");
      fireEvent.click(within(row(panel, "challenge")).getByTestId(inboxTestid.accept));
      await waitFor(() => {
        expect(window.location.pathname).toBe(`/match/${JOINED_MATCH}`);
      }, SOON);
      const joins = server.to("POST", "/api/rooms/HJK134/join");
      expect(joins).toHaveLength(1);
      expect(joins[0]?.body).toEqual({ mode: "random" });
      expect(server.to("POST", "/api/challenges/ch-1/decline")).toHaveLength(0);
      await waitFor(() => {
        expect(reads(server, "/api/daily")).toBeGreaterThan(before);
      }, SOON);
    },
    TEST_MS,
  );

  it(
    "R10807001 a Jlore Jlards challenge is answered in the lobby, which says its level",
    async () => {
      signIn("tok-inbox");
      serve(world({ incoming: [challenge("ch-1", { mode: "jlards" })] }));
      shell();
      const panel = await openPanel();
      const line = row(panel, "challenge");
      expect(within(line).getByTestId(inboxTestid.lobby)).toBeEnabled();
      expect(within(line).queryByTestId(inboxTestid.accept)).toBeNull();
    },
    TEST_MS,
  );

  it(
    "R3729002 a Best of 1 challenge joins with the remembered deck, once the decks are read",
    async () => {
      signIn("tok-inbox");
      window.localStorage.setItem(CHALLENGE_CHOICE_KEY, JSON.stringify({ mode: "bo1", deckId: "d-control", trioId: null }));
      const server = serve(world({ incoming: [challenge("ch-1", { mode: "bo1" })] }));
      shell();
      const panel = await openPanel();
      fireEvent.click(await within(panel).findByTestId(inboxTestid.accept, undefined, SOON));
      await waitFor(() => {
        expect(window.location.pathname).toBe(`/match/${JOINED_MATCH}`);
      }, SOON);
      expect(server.to("POST", "/api/rooms/HJK134/join")[0]?.body).toEqual({ mode: "bo1", deckId: "d-control" });
    },
    TEST_MS,
  );

  it(
    "R3729002 with no saved deck there is only Open in lobby, which opens the room's lobby",
    async () => {
      signIn("tok-inbox");
      serve(world({ incoming: [challenge("ch-1", { mode: "bo1" })] }), (call) =>
        call.method === "GET" && call.path === "/api/decks" ? { status: 200, body: { ...DECKS, decks: [] } } : undefined,
      );
      shell();
      const panel = await openPanel();
      const lobby = await within(panel).findByTestId(inboxTestid.lobby, undefined, SOON);
      expect(within(panel).queryByTestId(inboxTestid.accept)).toBeNull();
      fireEvent.click(lobby);
      await waitFor(() => {
        expect(window.location.pathname).toBe("/lobby/HJK134");
      }, SOON);
    },
    TEST_MS,
  );

  it(
    "R3729002 a refused join shows the server's words in the panel, and Open in lobby is offered",
    async () => {
      signIn("tok-inbox");
      const server = serve(world({ incoming: [challenge("ch-1")] }), (call) =>
        call.method === "POST" && call.path.endsWith("/join") ? refusal(409, "already_in_match", "finish your current match first") : undefined,
      );
      shell();
      const panel = await openPanel();
      expect(within(panel).queryByTestId(inboxTestid.lobby)).toBeNull();
      fireEvent.click(within(row(panel, "challenge")).getByTestId(inboxTestid.accept));
      expect(await within(panel).findByTestId(inboxTestid.error, undefined, SOON)).toHaveTextContent("finish your current match first");
      expect(window.location.pathname).toBe("/collection");
      expect(server.to("POST", "/api/rooms/HJK134/join")).toHaveLength(1);
      expect(within(row(panel, "challenge")).getByTestId(inboxTestid.accept)).not.toBeDisabled();
      expect(within(row(panel, "challenge")).getByTestId(inboxTestid.lobby)).toBeInTheDocument();
    },
    TEST_MS,
  );

  it(
    "R3729002 Decline declines it, the row goes and the badge counts one fewer",
    async () => {
      signIn("tok-inbox");
      const server = serve(world({ incoming: [challenge("ch-1"), challenge("ch-2")] }));
      shell();
      const panel = await openPanel();
      expect(within(panel).getAllByTestId(inboxTestid.item)).toHaveLength(2);
      fireEvent.click(within(row(panel, "challenge")).getByTestId(inboxTestid.decline));
      await waitFor(() => {
        expect(server.to("POST", "/api/challenges/ch-1/decline").length + server.to("POST", "/api/challenges/ch-2/decline").length).toBe(1);
      }, SOON);
      await waitFor(() => {
        expect(within(panel).getAllByTestId(inboxTestid.item)).toHaveLength(1);
      }, SOON);
      await waitFor(() => {
        expect(screen.getByTestId(inboxTestid.badge)).toHaveTextContent("1");
      }, SOON);
      expect(window.location.pathname).toBe("/collection");
    },
    TEST_MS,
  );

  it(
    "R3729002 a challenge that lapses leaves the inbox and the badge without another read",
    async () => {
      vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "Date"] });
      signIn("tok-inbox");
      const server = serve(world({ incoming: [challenge("ch-1", { expiresAt: new Date(Date.now() + 5_000).toISOString() })] }));
      shell();
      await settle({ advance: 1 });
      await waitFor(() => {
        expect(screen.getByTestId(inboxTestid.badge)).toHaveTextContent("1");
      }, SOON);
      const socialReads = reads(server, "/api/social");
      await settle({ advance: 6_000 });
      expect(screen.queryByTestId(inboxTestid.badge)).toBeNull();
      expect(reads(server, "/api/social")).toBeLessThanOrEqual(socialReads + 1);
    },
    TEST_MS,
  );

  const OUT_OF_REACH = refusal(500, "internal", "The decks are out of reach.");
  const TRIO = { id: "t-one", name: "Trio One", deckIds: ["d-aggro", "d-control", null], createdAt: 0, updatedAt: 0 };

  it(
    "R3729002 a failed decks read says so in the row, with no Accept, and Open in lobby stays",
    async () => {
      signIn("tok-inbox");
      serve(world({ incoming: [challenge("ch-1", { mode: "bo1" })] }), (call) =>
        call.method === "GET" && call.path === "/api/decks" ? OUT_OF_REACH : undefined,
      );
      shell();
      const panel = await openPanel();
      const notice = await within(panel).findByTestId(inboxTestid.decksFailed, undefined, SOON);
      expect(notice).toHaveTextContent(/^Your decks didn't load: /);
      expect(within(panel).getByTestId(inboxTestid.decksRetry)).toBeEnabled();
      expect(within(panel).queryByTestId(inboxTestid.accept)).toBeNull();
      expect(within(panel).getByTestId(inboxTestid.lobby)).toBeInTheDocument();
    },
    TEST_MS,
  );

  for (const mode of ["bo1", "bo3"] as const) {
    it(
      `R3729002 Try again reads the decks again and restores the remembered ${mode === "bo3" ? "trio" : "deck"} (${mode === "bo3" ? "Conquest" : "Best of 1"})`,
      async () => {
        signIn("tok-inbox");
        window.localStorage.setItem(CHALLENGE_CHOICE_KEY, JSON.stringify({ mode, deckId: "d-control", trioId: mode === "bo3" ? TRIO.id : null }));
        let failing = true;
        const server = serve(world({ incoming: [challenge("ch-1", { mode })] }), (call) => {
          if (call.method !== "GET" || call.path !== "/api/decks") return undefined;
          return failing ? OUT_OF_REACH : { status: 200, body: { ...DECKS, trios: [TRIO] } };
        });
        shell();
        const panel = await openPanel();
        const retry = await within(panel).findByTestId(inboxTestid.decksRetry, undefined, SOON);
        const line = row(panel, "challenge");

        failing = false;
        fireEvent.click(retry);
        const accept = await within(panel).findByTestId(inboxTestid.accept, undefined, SOON);
        expect(within(panel).queryByTestId(inboxTestid.decksFailed)).toBeNull();
        expect(within(panel).queryByTestId(inboxTestid.decksRetry)).toBeNull();
        expect(row(panel, "challenge")).toBe(line);

        fireEvent.click(accept);
        await waitFor(() => {
          expect(window.location.pathname).toBe(`/match/${JOINED_MATCH}`);
        }, SOON);
        expect(server.to("POST", "/api/rooms/HJK134/join")[0]?.body).toEqual(
          mode === "bo3" ? { mode, trioId: TRIO.id } : { mode, deckId: "d-control" },
        );
      },
      TEST_MS,
    );
  }

  it(
    "R3729002 a rate-limited decks read counts the wait down",
    async () => {
      vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "Date"] });
      signIn("tok-inbox");
      serve(world({ incoming: [challenge("ch-1", { mode: "bo1" })] }), (call) => {
        if (call.method !== "GET" || call.path !== "/api/decks") return undefined;
        const error = { code: "rate_limited", message: "slow down", details: { retryAfterMs: 60_000 } };
        return { status: 429, body: { ...error, error } };
      });
      shell();
      await settle({ advance: 1 });
      const panel = await openPanel();
      await settle({ advance: 1 });
      const retry = await within(panel).findByTestId(inboxTestid.decksRetry, undefined, SOON);
      expect(retry).toBeDisabled();
      expect(retry).toHaveTextContent(/Try again in \d+ s/);
    },
    TEST_MS,
  );

  it(
    "R3729002 the lists' Try again still only refreshes the lists, not the decks",
    async () => {
      signIn("tok-inbox");
      let failing = true;
      const server = serve(world({ incoming: [challenge("ch-1", { mode: "bo1" })] }), (call) => {
        if (call.method !== "GET") return undefined;
        if (call.path === "/api/decks") return OUT_OF_REACH;
        return failing && call.path === "/api/friends" ? refusal(500, "internal", "Out of reach.") : undefined;
      });
      shell();
      const panel = await openPanel();
      await within(panel).findByTestId(inboxTestid.decksFailed, undefined, SOON);
      const retry = await within(panel).findByTestId(inboxTestid.retry, undefined, SOON);
      const decksBefore = reads(server, "/api/decks");
      const friendsBefore = reads(server, "/api/friends");

      failing = false;
      fireEvent.click(retry);
      await waitFor(() => {
        expect(reads(server, "/api/friends")).toBeGreaterThan(friendsBefore);
      }, SOON);
      await waitFor(() => {
        expect(within(panel).queryByTestId(inboxTestid.unchecked)).toBeNull();
      }, SOON);
      expect(reads(server, "/api/decks")).toBe(decksBefore);
      expect(within(panel).getByTestId(inboxTestid.decksFailed)).toBeInTheDocument();
    },
    TEST_MS,
  );
});

describe("R3729002 the other kinds in the inbox", () => {
  it(
    "R3729002 a friend request is accepted or declined in the row, and the lists are read again",
    async () => {
      signIn("tok-inbox");
      const state = world({ requests: [REQUEST, { ...REQUEST, requestId: "rq-2", createdAt: "2026-10-15T09:00:00.000Z" }] });
      const server = serve(state);
      shell();
      const panel = await openPanel();
      expect(within(panel).getAllByTestId(inboxTestid.item).map((each) => each.getAttribute("data-key"))).toEqual(["request:rq-1", "request:rq-2"]);
      expect(within(row(panel, "request")).getByText(/wants to be friends/)).toBeInTheDocument();

      const friendsBefore = reads(server, "/api/friends");
      fireEvent.click(within(row(panel, "request")).getByTestId(inboxTestid.accept));
      await waitFor(() => {
        expect(server.to("POST", "/api/friends/requests/rq-1/accept")).toHaveLength(1);
      }, SOON);
      await waitFor(() => {
        expect(within(panel).getAllByTestId(inboxTestid.item)).toHaveLength(1);
      }, SOON);
      expect(reads(server, "/api/friends")).toBeGreaterThan(friendsBefore);

      fireEvent.click(within(row(panel, "request")).getByTestId(inboxTestid.decline));
      await waitFor(() => {
        expect(server.to("POST", "/api/friends/requests/rq-2/decline")).toHaveLength(1);
      }, SOON);
      expect(await within(panel).findByTestId(inboxTestid.empty, undefined, SOON)).toBeInTheDocument();
    },
    TEST_MS,
  );

  it(
    "R3729002 a refused answer shows the server's words in the panel and the row stays",
    async () => {
      signIn("tok-inbox");
      serve(world({ requests: [REQUEST] }), (call) =>
        call.method === "POST" && call.path.endsWith("/accept") ? refusal(409, "friend_limit", "You have as many friends as a list can hold.") : undefined,
      );
      shell();
      const panel = await openPanel();
      fireEvent.click(within(row(panel, "request")).getByTestId(inboxTestid.accept));
      expect(await within(panel).findByTestId(inboxTestid.error, undefined, SOON)).toHaveTextContent("You have as many friends as a list can hold.");
      expect(row(panel, "request")).toBeInTheDocument();
    },
    TEST_MS,
  );

  it(
    "R3729002 a shared replay's Watch goes to Play together with the replay named",
    async () => {
      signIn("tok-inbox");
      serve(world({ shared: [SHARED] }));
      shell();
      const panel = await openPanel();
      expect(within(row(panel, "replay")).getByText(/Shared by/)).toBeInTheDocument();
      fireEvent.click(within(row(panel, "replay")).getByTestId(inboxTestid.watch));
      expect(window.location.pathname).toBe("/together");
      expect(window.location.search).toBe("?section=shared&replay=m-shared-1");
      await waitFor(() => {
        expect(screen.queryByTestId(inboxTestid.panel)).toBeNull();
      }, SOON);
    },
    TEST_MS,
  );

  it(
    "R3729002 a lobby invite the tab was sent shows Join and Dismiss; Join goes to the lobby, Dismiss drops it",
    async () => {
      signIn("tok-inbox");
      serve(world());
      shell();
      await bell();
      act(() => {
        noteInvite({ code: "K7Q2XM", format: "duel", from: ANN }, Date.now() - 5_000);
        noteInvite({ code: "COOPCD", format: "coop", from: BOB });
      });
      await waitFor(() => {
        expect(screen.getByTestId(inboxTestid.badge)).toHaveTextContent("2");
      }, SOON);
      const panel = await openPanel();
      const invites = within(panel).getAllByTestId(inboxTestid.item);
      expect(invites.map((each) => each.getAttribute("data-key"))).toEqual(["invite:COOPCD", "invite:K7Q2XM"]);
      expect(invites[0]).toHaveTextContent("Bob#3 invites you to a co-op lobby");
      expect(invites[1]).toHaveTextContent("Ann#2 invites you to a 1v1 lobby");

      fireEvent.click(within(invites[0] as HTMLElement).getByTestId(inboxTestid.dismiss));
      expect(within(panel).getAllByTestId(inboxTestid.item)).toHaveLength(1);
      expect(window.location.pathname).toBe("/collection");

      fireEvent.click(within(row(panel, "invite")).getByTestId(inboxTestid.join));
      expect(window.location.pathname).toBe("/lobby/K7Q2XM");
      await waitFor(() => {
        expect(screen.queryByTestId(inboxTestid.panel)).toBeNull();
      }, SOON);
      fireEvent.click(await bell());
      expect(await screen.findByTestId(inboxTestid.empty, undefined, SOON)).toBeInTheDocument();
    },
    TEST_MS,
  );

  it(
    "R3729002 a 2v2 lobby invite is worded as one, not as a 1v1",
    async () => {
      signIn("tok-inbox");
      serve(world());
      shell();
      await bell();
      act(() => {
        noteInvite({ code: "TWOVTW", format: "2v2", from: ANN });
      });
      const panel = await openPanel();
      expect(row(panel, "invite")).toHaveTextContent("Ann#2 invites you to a 2v2 lobby");
    },
    TEST_MS,
  );

  it(
    "R3729002 a daily game on the player's move shows its time left and Play opens the game; a daily challenge opens the Daily screen and declines inline",
    async () => {
      signIn("tok-inbox");
      const state = world({
        daily: { games: [game("g-1")], challenges: { incoming: [dailyChallenge("dc-1")], outgoing: [] }, seeks: [], waiting: 1 },
        dailyWaiting: 1,
      });
      const server = serve(state);
      shell();
      const panel = await openPanel();
      await waitFor(() => {
        expect(kinds(panel)).toEqual(["dailyMove", "dailyChallenge"]);
      }, SOON);

      const move = row(panel, "dailyMove");
      expect(move).toHaveTextContent("Bob#3");
      expect(move).toHaveTextContent(/Your move · 1 d 6 h left/);
      const play = within(move).getByTestId(inboxTestid.play);
      expect(play).toHaveAttribute("href", "/daily/g-1");

      const challengeRow = row(panel, "dailyChallenge");
      expect(challengeRow).toHaveTextContent("Ann#2 challenged you");
      expect(challengeRow).toHaveTextContent("All random · 3 days per move");
      expect(within(challengeRow).getByTestId(inboxTestid.open)).toHaveAttribute("href", "/daily");
      expect(within(challengeRow).queryByTestId(inboxTestid.accept)).toBeNull();

      fireEvent.click(within(challengeRow).getByTestId(inboxTestid.decline));
      await waitFor(() => {
        expect(server.to("POST", "/api/daily/challenges/dc-1/decline")).toHaveLength(1);
      }, SOON);
      await waitFor(() => {
        expect(kinds(panel)).toEqual(["dailyMove"]);
      }, SOON);

      fireEvent.click(within(row(panel, "dailyMove")).getByTestId(inboxTestid.play));
      expect(window.location.pathname).toBe("/daily/g-1");
    },
    TEST_MS,
  );
});

describe("R9175000 a daily challenge's format in the inbox", () => {
  it(
    "R9175000 a daily challenge's inbox row names its format, and All sets names none",
    async () => {
      signIn("tok-inbox");
      const incoming = [{ ...dailyChallenge("dc-core"), format: "core" as const }, dailyChallenge("dc-all")];
      serve(world({ daily: { games: [], challenges: { incoming, outgoing: [] }, seeks: [], waiting: 0 } }));
      shell();
      const panel = await openPanel();
      const keyed = (key: string): HTMLElement | undefined =>
        within(panel)
          .queryAllByTestId(inboxTestid.item)
          .find((entry) => entry.getAttribute("data-key") === key);
      await waitFor(() => {
        expect(keyed("dailyChallenge:dc-core")).toBeDefined();
        expect(keyed("dailyChallenge:dc-all")).toBeDefined();
      }, SOON);
      const core = must(keyed("dailyChallenge:dc-core"), "the Core challenge");
      expect(within(core).getByTestId(inboxTestid.format)).toHaveTextContent("Core");
      expect(core).toHaveTextContent("All random · 3 days per move");
      expect(within(must(keyed("dailyChallenge:dc-all"), "the All sets challenge")).queryByTestId(inboxTestid.format)).toBeNull();
    },
    TEST_MS,
  );
});

describe("R3729002 what the bell reads", () => {
  it(
    "R3729002 the lists are read at the first social read, not again within INBOX_MIN_GAP_MS, and again at the poll",
    async () => {
      vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "Date"] });
      signIn("tok-inbox");
      const server = serve(world());
      shell();
      await settle({ advance: 1 });
      await waitFor(() => {
        expect(reads(server, "/api/daily")).toBe(1);
      }, SOON);
      expect(reads(server, "/api/friends")).toBe(1);
      expect(reads(server, "/api/replays/shared")).toBe(1);

      // Social reads land every SOCIAL_POLL_MS, and a read of the lists is asked for each, but none is sent inside the gap.
      await settle({ advance: INBOX_MIN_GAP_MS - SOCIAL_POLL_MS });
      expect(reads(server, "/api/social")).toBeGreaterThan(2);
      expect(reads(server, "/api/daily")).toBe(1);

      await settle({ advance: INBOX_POLL_MS });
      expect(reads(server, "/api/daily")).toBeGreaterThan(1);
      expect(reads(server, "/api/friends")).toBe(reads(server, "/api/daily"));
    },
    TEST_MS,
  );

  it(
    "R3729002 a list that fails to read keeps the one before it, and the inbox does not empty",
    async () => {
      signIn("tok-inbox");
      let failing = false;
      const server = serve(world({ requests: [REQUEST] }), (call) =>
        failing && call.path === "/api/friends" ? refusal(500, "internal", "The friends are out of reach.") : undefined,
      );
      shell();
      const first = await openPanel();
      await within(first).findByTestId(inboxTestid.item, undefined, SOON);
      fireEvent.keyDown(document.body, { key: "Escape" });
      await waitFor(() => {
        expect(screen.queryByTestId(inboxTestid.panel)).toBeNull();
      }, SOON);
      failing = true;
      const before = reads(server, "/api/friends");
      const panel = await openPanel();
      await waitFor(() => {
        expect(reads(server, "/api/friends")).toBeGreaterThan(before);
      }, SOON);
      await settle({ macrotasks: 3 });
      expect(kinds(panel)).toEqual(["request"]);
      expect(screen.getByTestId(inboxTestid.badge)).toHaveTextContent("1");
    },
    TEST_MS,
  );
});

describe("R5659000 an answer in the panel takes its toast away", () => {
  function shellWithToast(): void {
    render(
      <>
        <ChallengeToast />
        <NotificationToast />
        <InboxBell />
      </>,
    );
  }

  function feedRow(id: number, kind: "friendRequest" | "dailyChallenge", subject: string): FeedNotification {
    return {
      id,
      kind,
      actor: kind === "friendRequest" ? BOB : ANN,
      subject,
      payload: kind === "dailyChallenge" ? { mode: "random", perMoveDays: 3 } : {},
      createdAt: Date.now(),
      read: false,
    };
  }

  function keyed(panel: HTMLElement, key: string): HTMLElement {
    return must(panel.querySelector<HTMLElement>(`[data-testid="${inboxTestid.item}"][data-key="${key}"]`), `the ${key} row`);
  }

  async function liveSocket(fake: { sockets: FakeSocket[] }): Promise<FakeSocket> {
    await waitFor(() => {
      expect(fake.sockets.length).toBeGreaterThan(0);
    }, SOON);
    const socket = must(fake.sockets.at(-1), "the tab's social socket");
    socket.open();
    return socket;
  }

  it(
    "R5659000 accepting or declining a friend request, or declining a daily challenge, takes the toast of that one and no other",
    async () => {
      const fake = fakeSockets();
      setSocialSocketFactory(fake.factory);
      try {
        signIn("tok-inbox");
        const server = serve(
          world({
            requests: [REQUEST, { ...REQUEST, requestId: "rq-2", createdAt: "2026-10-15T09:00:00.000Z" }],
            daily: { games: [], challenges: { incoming: [dailyChallenge("dc-1")], outgoing: [] }, seeks: [], waiting: 0 },
          }),
        );
        shellWithToast();
        const panel = await openPanel();
        await waitFor(() => {
          expect(within(panel).getAllByTestId(inboxTestid.item)).toHaveLength(3);
        }, SOON);
        const socket = await liveSocket(fake);

        socket.deliver({ type: "notification", notification: feedRow(1, "friendRequest", "rq-1") });
        expect(await screen.findByTestId(inboxTestid.toast, undefined, SOON)).toHaveAttribute("data-kind", "friendRequest");

        fireEvent.click(within(keyed(panel, "request:rq-2")).getByTestId(inboxTestid.decline));
        await waitFor(() => {
          expect(server.to("POST", "/api/friends/requests/rq-2/decline")).toHaveLength(1);
        }, SOON);
        await settle();
        expect(screen.getByTestId(inboxTestid.toast)).toHaveAttribute("data-kind", "friendRequest");

        await waitFor(() => {
          expect(within(keyed(panel, "request:rq-1")).getByTestId(inboxTestid.accept)).toBeEnabled();
        }, SOON);
        fireEvent.click(within(keyed(panel, "request:rq-1")).getByTestId(inboxTestid.accept));
        await waitFor(() => {
          expect(screen.queryByTestId(inboxTestid.toast)).toBeNull();
        }, SOON);
        expect(server.to("POST", "/api/friends/requests/rq-1/accept")).toHaveLength(1);

        socket.deliver({ type: "notification", notification: feedRow(2, "dailyChallenge", "dc-1") });
        expect(await screen.findByTestId(inboxTestid.toast, undefined, SOON)).toHaveAttribute("data-kind", "dailyChallenge");
        await waitFor(() => {
          expect(within(keyed(panel, "dailyChallenge:dc-1")).getByTestId(inboxTestid.decline)).toBeEnabled();
        }, SOON);
        fireEvent.click(within(keyed(panel, "dailyChallenge:dc-1")).getByTestId(inboxTestid.decline));
        await waitFor(() => {
          expect(screen.queryByTestId(inboxTestid.toast)).toBeNull();
        }, SOON);
        expect(server.to("POST", "/api/daily/challenges/dc-1/decline")).toHaveLength(1);
      } finally {
        setSocialSocketFactory(null);
      }
    },
    TEST_MS,
  );

  it(
    "R5659000 a refused answer leaves the toast",
    async () => {
      const fake = fakeSockets();
      setSocialSocketFactory(fake.factory);
      try {
        signIn("tok-inbox");
        serve(world({ requests: [REQUEST] }), (call) =>
          call.method === "POST" && call.path.endsWith("/accept") ? refusal(409, "friend_limit", "You have as many friends as a list can hold.") : undefined,
        );
        shellWithToast();
        const panel = await openPanel();
        await waitFor(() => {
          expect(within(panel).getAllByTestId(inboxTestid.item)).toHaveLength(1);
        }, SOON);
        const socket = await liveSocket(fake);
        socket.deliver({ type: "notification", notification: feedRow(1, "friendRequest", "rq-1") });
        expect(await screen.findByTestId(inboxTestid.toast, undefined, SOON)).toHaveAttribute("data-kind", "friendRequest");

        fireEvent.click(within(keyed(panel, "request:rq-1")).getByTestId(inboxTestid.accept));
        expect(await within(panel).findByTestId(inboxTestid.error, undefined, SOON)).toHaveTextContent("You have as many friends as a list can hold.");
        await settle();
        expect(screen.getByTestId(inboxTestid.toast)).toHaveAttribute("data-kind", "friendRequest");
      } finally {
        setSocialSocketFactory(null);
      }
    },
    TEST_MS,
  );
});

describe("R5857000 the inbox says when it is still checking, or could not check, its lists", () => {
  const LISTS = new Set(["/api/daily", "/api/friends", "/api/replays/shared"]);

  it(
    "R5857000 reads failing on first load show a notice with Try again, never the empty state, and Try again lists what waits",
    async () => {
      signIn("tok-inbox");
      let failing = true;
      const server = serve(world({ requests: [REQUEST], shared: [SHARED] }), (call) =>
        failing && call.method === "GET" && LISTS.has(call.path) ? refusal(500, "internal", "Out of reach.") : undefined,
      );
      shell();
      const panel = await openPanel();
      const notice = await within(panel).findByTestId(inboxTestid.unchecked, undefined, SOON);
      expect(notice).toHaveTextContent("Couldn't check your daily games, your friend requests, and your shared replays.");
      expect(within(panel).queryByTestId(inboxTestid.empty)).toBeNull();
      expect(within(panel).queryByTestId(inboxTestid.checking)).toBeNull();
      expect(panel).not.toHaveTextContent("Nothing is waiting for you.");

      failing = false;
      const before = reads(server, "/api/friends");
      fireEvent.click(within(panel).getByTestId(inboxTestid.retry));
      await waitFor(() => {
        expect(kinds(panel)).toEqual(["request", "replay"]);
      }, SOON);
      expect(reads(server, "/api/friends")).toBeGreaterThan(before);
      expect(within(panel).queryByTestId(inboxTestid.unchecked)).toBeNull();
      expect(within(panel).queryByTestId(inboxTestid.empty)).toBeNull();
    },
    TEST_MS,
  );

  it(
    "R5857000 reads held unanswered show Checking\u2026, not the empty state",
    async () => {
      signIn("tok-inbox");
      serve(world(), (call) => (call.method === "GET" && LISTS.has(call.path) ? new Promise<Reply>(() => {}) : undefined));
      shell();
      const panel = await openPanel();
      expect(await within(panel).findByTestId(inboxTestid.checking, undefined, SOON)).toHaveTextContent("Checking\u2026");
      await settle({ macrotasks: 3 });
      expect(within(panel).queryByTestId(inboxTestid.empty)).toBeNull();
      expect(within(panel).queryByTestId(inboxTestid.unchecked)).toBeNull();
    },
    TEST_MS,
  );

  it(
    "R5857000 a read that fails after one answered keeps its items, with neither the empty state nor a notice",
    async () => {
      signIn("tok-inbox");
      let failing = false;
      const server = serve(world({ requests: [REQUEST] }), (call) =>
        failing && call.method === "GET" && LISTS.has(call.path) ? refusal(500, "internal", "Out of reach.") : undefined,
      );
      shell();
      const first = await openPanel();
      await within(first).findByTestId(inboxTestid.item, undefined, SOON);
      fireEvent.keyDown(document.body, { key: "Escape" });
      await waitFor(() => {
        expect(screen.queryByTestId(inboxTestid.panel)).toBeNull();
      }, SOON);
      failing = true;
      const before = reads(server, "/api/friends");
      const panel = await openPanel();
      await waitFor(() => {
        expect(reads(server, "/api/friends")).toBeGreaterThan(before);
      }, SOON);
      await settle({ macrotasks: 3 });
      expect(kinds(panel)).toEqual(["request"]);
      expect(within(panel).queryByTestId(inboxTestid.empty)).toBeNull();
      expect(within(panel).queryByTestId(inboxTestid.unchecked)).toBeNull();
      expect(within(panel).queryByTestId(inboxTestid.checking)).toBeNull();
    },
    TEST_MS,
  );

  it(
    "R5857000 a poll over lists already read never shows Checking\u2026",
    async () => {
      vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "Date"] });
      signIn("tok-inbox");
      let hold = false;
      const server = serve(world({ requests: [REQUEST] }), (call) =>
        hold && call.method === "GET" && LISTS.has(call.path) ? new Promise<Reply>(() => {}) : undefined,
      );
      shell();
      await settle({ advance: 1 });
      await waitFor(() => {
        expect(reads(server, "/api/daily")).toBe(1);
      }, SOON);
      fireEvent.click(await bell());
      const panel = await screen.findByTestId(inboxTestid.panel, undefined, SOON);
      await waitFor(() => {
        expect(kinds(panel)).toEqual(["request"]);
      }, SOON);
      hold = true;
      const before = reads(server, "/api/daily");
      await settle({ advance: INBOX_POLL_MS });
      expect(reads(server, "/api/daily")).toBeGreaterThan(before);
      expect(within(panel).queryByTestId(inboxTestid.checking)).toBeNull();
      expect(kinds(panel)).toEqual(["request"]);
    },
    TEST_MS,
  );
});

describe("R9213000 a changed dailyWaiting inside the gap", () => {
  const listed = (games: DailyGameSummary[]): DailyList => ({ games, challenges: { incoming: [], outgoing: [] }, seeks: [], waiting: games.length });

  /** The bell over a world whose lists are read, on fake timers. */
  async function read(state: World, special?: (call: Call) => Reply | undefined): Promise<StubServer> {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "Date"] });
    signIn("tok-inbox");
    const server = serve(state, special);
    shell();
    await settle({ advance: 1 });
    await waitFor(() => {
      expect(reads(server, "/api/daily")).toBe(1);
    }, SOON);
    await settle({ macrotasks: 3 });
    return server;
  }

  /** The daily game moves on, and the next social read says so. */
  async function move(state: World, games: DailyGameSummary[]): Promise<void> {
    state.daily = listed(games);
    state.dailyWaiting = games.length;
    await settle({ advance: SOCIAL_POLL_MS, macrotasks: 3 });
  }

  it(
    "R9213000 a dailyWaiting that falls from 1 to 0 inside the gap reads the daily list again, alone, and the badge drops the game",
    async () => {
      const state = world({ daily: listed([game("g-1")]), dailyWaiting: 1 });
      const server = await read(state);
      expect(screen.getByTestId(inboxTestid.badge)).toHaveTextContent("1");
      const start = Date.now();

      await move(state, []);
      await waitFor(() => {
        expect(screen.queryByTestId(inboxTestid.badge)).toBeNull();
      }, SOON);
      expect(Date.now() - start).toBeLessThan(INBOX_MIN_GAP_MS);
      expect(reads(server, "/api/daily")).toBe(2);
      expect(reads(server, "/api/friends")).toBe(1);
      expect(reads(server, "/api/replays/shared")).toBe(1);
    },
    TEST_MS,
  );

  it(
    "R9213000 a dailyWaiting that rises from 0 to 1 inside the gap shows the badge before the poll",
    async () => {
      const state = world();
      const server = await read(state);
      expect(screen.queryByTestId(inboxTestid.badge)).toBeNull();
      const start = Date.now();

      await move(state, [game("g-1")]);
      await waitFor(() => {
        expect(screen.getByTestId(inboxTestid.badge)).toHaveTextContent("1");
      }, SOON);
      expect(Date.now() - start).toBeLessThan(INBOX_MIN_GAP_MS);
      expect(reads(server, "/api/daily")).toBe(2);
    },
    TEST_MS,
  );

  it(
    "R9213000 a count that changed while no bell was mounted is caught when the bell mounts again",
    async () => {
      vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "Date"] });
      signIn("tok-inbox");
      const state = world();
      const server = serve(state);
      const view = render(
        <>
          <ChallengeToast />
          <InboxBell />
        </>,
      );
      await settle({ advance: 1 });
      await waitFor(() => {
        expect(reads(server, "/api/daily")).toBe(1);
      }, SOON);
      const start = Date.now();
      view.rerender(
        <>
          <ChallengeToast />
        </>,
      );

      await move(state, [game("g-1")]);
      expect(reads(server, "/api/daily")).toBe(1);
      view.rerender(
        <>
          <ChallengeToast />
          <InboxBell />
        </>,
      );
      await waitFor(() => {
        expect(screen.getByTestId(inboxTestid.badge)).toHaveTextContent("1");
      }, SOON);
      expect(Date.now() - start).toBeLessThan(INBOX_MIN_GAP_MS);
      expect(reads(server, "/api/daily")).toBe(2);
      expect(reads(server, "/api/friends")).toBe(1);
    },
    TEST_MS,
  );

  it(
    "R9213000 a daily list that fails to read is asked for once per change of the count",
    async () => {
      const state = world({ daily: listed([game("g-1")]), dailyWaiting: 1 });
      const server = await read(state);
      const start = Date.now();

      state.daily = null;
      state.dailyWaiting = 0;
      await settle({ advance: SOCIAL_POLL_MS, macrotasks: 3 });
      expect(reads(server, "/api/daily")).toBe(2);
      const social = reads(server, "/api/social");
      await settle({ advance: SOCIAL_POLL_MS, macrotasks: 3 });
      expect(reads(server, "/api/social")).toBeGreaterThan(social);
      expect(Date.now() - start).toBeLessThan(INBOX_MIN_GAP_MS);
      expect(reads(server, "/api/daily")).toBe(2);
      expect(screen.getByTestId(inboxTestid.badge)).toHaveTextContent("1");
    },
    TEST_MS,
  );

  it(
    "R9213000 a change of the count while the first reads are out keeps their friends and shared answers, and the older daily answer does not replace the newer",
    async () => {
      const state = world({ daily: listed([game("g-1")]), dailyWaiting: 1 });
      const release: (() => void)[] = [];
      const held = (body: unknown): Promise<Reply> =>
        new Promise<Reply>((resolve) => {
          release.push(() => {
            resolve({ status: 200, body });
          });
        });
      let dailyAsked = 0;
      vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "Date"] });
      signIn("tok-inbox");
      const server = serve(state, (call) => {
        if (call.method !== "GET") return undefined;
        if (call.path === "/api/daily") {
          dailyAsked += 1;
          return dailyAsked === 1 ? held(state.daily) : undefined;
        }
        if (call.path === "/api/friends") return held({ friends: [], incoming: [REQUEST], outgoing: [], blocked: [] });
        return call.path === "/api/replays/shared" ? held({ shared: [SHARED] }) : undefined;
      });
      shell();
      await settle({ advance: 1 });
      await waitFor(() => {
        expect(release).toHaveLength(3);
      }, SOON);

      await move(state, []);
      expect(reads(server, "/api/daily")).toBe(2);
      await act(async () => {
        for (const answer of release) answer();
        await settle({ macrotasks: 3, act: false });
      });
      const panel = await openPanel();
      await waitFor(() => {
        expect(kinds(panel)).toEqual(["request", "replay"]);
      }, SOON);
    },
    TEST_MS,
  );

  it(
    "R9213000 a full read records the count too, so the next social read with that count sends nothing",
    async () => {
      const state = world();
      const server = await read(state);
      vi.setSystemTime(Date.now() + INBOX_MIN_GAP_MS);

      await move(state, [game("g-1")]);
      expect(reads(server, "/api/daily")).toBe(2);
      expect(reads(server, "/api/friends")).toBe(2);
      expect(reads(server, "/api/replays/shared")).toBe(2);
      const social = reads(server, "/api/social");
      await settle({ advance: SOCIAL_POLL_MS, macrotasks: 3 });
      expect(reads(server, "/api/social")).toBeGreaterThan(social);
      expect(reads(server, "/api/daily")).toBe(2);
    },
    TEST_MS,
  );
});
