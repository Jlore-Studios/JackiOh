// R4039001: the inbox's Recent section, the notification feed the server keeps (R4039000), and the bell's dot.
// The server is a stubbed `fetch` (`test/stubServer.ts`) and the shell's challenge toast is rendered beside the
// bell, as `main.tsx` mounts it: it is the one social poll the bell reads. Each row says what happened in words
// and opens where it happened; opening the panel marks the feed read up to the newest row shown. Show older
// waits and fails in its own place, apart from the newest page's failure.

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { paths } from "../net/navigate.ts";
import type { FeedNotification } from "../net/notifications.ts";
import { at, meBody, must, refusal, signIn, stubServer, type Reply, type StubServer } from "../test/stubServer.ts";
import { fakeSockets, type FakeSocket } from "../test/fakeSocket.ts";
import { ChallengeToast } from "../together/ChallengeToast.tsx";
import { setSocialSocketFactory } from "../together/socialSocket.ts";
import { feedLine, feedPath, resetFeedForTests } from "./feed.ts";
import { InboxBell } from "./InboxBell.tsx";
import { forgetInvites } from "./invites.ts";
import { resetInboxForTests } from "./store.ts";
import { inboxTestid } from "./testids.ts";
import { expectOneLanguage } from "../test/oneLanguage.ts";

const SOON = { timeout: 8_000 } as const;
const TEST_MS = 15_000;
const HOUR_MS = 60 * 60 * 1000;

const ME = { profileId: "profile-1", username: "Me#1" };
const ANN = { profileId: "f-ann", username: "Ann#2" };

function row(id: number, kind: FeedNotification["kind"], over: Partial<FeedNotification> = {}): FeedNotification {
  return { id, kind, actor: ANN, subject: `s-${String(id)}`, payload: {}, createdAt: Date.now() - 2 * HOUR_MS, read: true, ...over };
}

type World = {
  feed: FeedNotification[];
  unread: number;
  challenge: boolean;
  failing: boolean;
  /** Fails only the reads of an older page. */
  failingOlder: boolean;
  /** Which page reads wait in `held` for the test to answer. */
  holdOlder: boolean;
  holdNewest: boolean;
  /** Each held read, oldest first: answers it as the server had it when it was sent, or with `over`. */
  held: ((over?: Reply) => void)[];
  markFails: number;
};

const PAGE = 3;

function world(over: Partial<World> = {}): World {
  return { feed: [], unread: 0, challenge: false, failing: false, failingOlder: false, holdOlder: false, holdNewest: false, held: [], markFails: 0, ...over };
}

function unreachable(): Reply {
  return refusal(500, "internal", "The notifications are out of reach.");
}

function serve(state: World): StubServer {
  return stubServer((call) => {
    const { method, path, query } = call;
    if (path === "/api/auth/me") return { status: 200, body: meBody() };
    if (method === "GET" && path === "/api/social") {
      const incoming = state.challenge
        ? [{ challengeId: "ch-1", from: ANN, to: ME, roomCode: "HJK134", mode: "random", expiresAt: new Date(Date.now() + 90_000).toISOString() }]
        : [];
      return { status: 200, body: { incoming, outgoing: [], unread: {}, dailyWaiting: 0, notificationsUnread: state.unread } };
    }
    if (method === "GET" && path === "/api/friends") return { status: 200, body: { friends: [], incoming: [], outgoing: [], blocked: [] } };
    if (method === "GET" && path === "/api/replays/shared") return { status: 200, body: { shared: [] } };
    if (method === "GET" && path === "/api/daily") return { status: 200, body: { games: [], challenges: { incoming: [], outgoing: [] }, seeks: [], waiting: 0 } };
    if (method === "GET" && path === "/api/duos/live") return { status: 200, body: { matchId: null } };
    if (method === "POST" && path === "/api/presence") return { status: 204 };
    if (method === "GET" && path === "/api/notifications") {
      const before = query.get("before");
      if (state.failing || (state.failingOlder && before !== null)) return unreachable();
      const older = before === null ? state.feed : state.feed.filter((each) => each.id < Number(before));
      const page = older.slice(0, PAGE);
      const nextBefore = older.length > PAGE ? (page.at(-1)?.id ?? null) : null;
      const reply: Reply = { status: 200, body: { notifications: page, nextBefore, unread: state.feed.filter((each) => !each.read).length } };
      if (!(before === null ? state.holdNewest : state.holdOlder)) return reply;
      return new Promise<Reply>((resolve) => {
        state.held.push((over) => {
          resolve(over ?? reply);
        });
      });
    }
    if (method === "POST" && path === "/api/notifications/read") {
      if (state.markFails > 0) {
        state.markFails -= 1;
        return refusal(500, "internal", "The mark did not land.");
      }
      const upTo = (call.body as { upTo?: number } | undefined)?.upTo ?? Number.POSITIVE_INFINITY;
      state.feed = state.feed.map((each) => (each.id <= upTo ? { ...each, read: true } : each));
      state.unread = state.feed.filter((each) => !each.read).length;
      return { status: 200, body: { unread: state.unread } };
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

async function openPanel(): Promise<HTMLElement> {
  fireEvent.click(await screen.findByTestId(inboxTestid.bell, undefined, SOON));
  return screen.findByTestId(inboxTestid.panel, undefined, SOON);
}

function recentRows(panel: HTMLElement): HTMLElement[] {
  return within(panel).queryAllByTestId(inboxTestid.recentRow);
}

/** Rows `newest` down to `oldest`, all read. */
function rows(newest: number, oldest: number): FeedNotification[] {
  return Array.from({ length: newest - oldest + 1 }, (_, index) => row(newest - index, "friendAccepted"));
}

async function shows(panel: HTMLElement, count: number): Promise<void> {
  await waitFor(() => {
    expect(recentRows(panel)).toHaveLength(count);
  }, SOON);
}

async function closePanel(): Promise<void> {
  fireEvent.click(screen.getByTestId(inboxTestid.close));
  await waitFor(() => {
    expect(screen.queryByTestId(inboxTestid.panel)).toBeNull();
  }, SOON);
}

async function held(state: World, count: number): Promise<void> {
  await waitFor(() => {
    expect(state.held).toHaveLength(count);
  }, SOON);
}

/** Answers the held read at `index`, and lets all that follows from it run. */
async function release(state: World, index: number, over?: Reply): Promise<void> {
  await act(async () => {
    must(state.held[index], "a held read")(over);
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

/** How many reads of an older page were sent, and the cursor of each. */
function olderReads(server: StubServer): (string | null)[] {
  return server.to("GET", "/api/notifications").flatMap((call) => {
    const before = call.query.get("before");
    return before === null ? [] : [before];
  });
}

/** The tab's social socket, open, and what pushes a feed's new rows down it. */
function pushSocket(state: World, fake: ReturnType<typeof fakeSockets>): (added: FeedNotification[]) => void {
  const socket: FakeSocket = must(fake.sockets.at(-1), "the tab's social socket");
  socket.open();
  return (added) => {
    state.feed = [...added, ...state.feed];
    act(() => {
      socket.deliver({ type: "notification", notification: must(added[0], "a new row") });
    });
  };
}

beforeEach(() => {
  window.localStorage.clear();
  resetInboxForTests();
  resetFeedForTests();
  at("/collection");
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  forgetInvites();
  setSocialSocketFactory(null);
  resetLocaleForTests();
  window.localStorage.clear();
});

describe("R4039001 the inbox's Recent section", () => {
  it(
    "R4039001 Recent lists the feed newest first in words, a dot on each unread row, and Show older reads the page before",
    async () => {
      signIn("tok-feed");
      const server = serve(
        world({
          feed: [
            row(9, "dailyMove", { read: false }),
            row(8, "friendRequest", { read: false }),
            row(7, "replayShared"),
            row(6, "dailyEnded", { payload: { outcome: "win", reason: "disconnect" } }),
            row(5, "friendAccepted", { actor: null }),
          ],
          unread: 2,
        }),
      );
      shell();
      const panel = await openPanel();
      expect(within(panel).getByText("Waiting on you")).toBeInTheDocument();
      expect(within(panel).getByText("Recent")).toBeInTheDocument();
      await waitFor(() => {
        expect(recentRows(panel)).toHaveLength(PAGE);
      }, SOON);
      const shown = recentRows(panel);
      expect(shown.map((each) => each.getAttribute("data-kind"))).toEqual(["dailyMove", "friendRequest", "replayShared"]);
      expect(shown.map((each) => each.getAttribute("data-unread"))).toEqual(["true", "true", "false"]);
      expect(shown[0]).toHaveTextContent("Your move against Ann#2");
      expect(shown[0]).toHaveTextContent("2 h ago");
      expect(shown[1]).toHaveTextContent("Ann#2 sent you a friend request");
      expect(shown.map((each) => within(each).queryByTestId(inboxTestid.recentDot) !== null)).toEqual([true, true, false]);

      fireEvent.click(within(panel).getByTestId(inboxTestid.older));
      await waitFor(() => {
        expect(recentRows(panel)).toHaveLength(5);
      }, SOON);
      expect(server.to("GET", "/api/notifications").at(-1)?.query.get("before")).toBe("7");
      const all = recentRows(panel);
      expect(all[3]).toHaveTextContent("Your daily game with Ann#2 ended: you won on time");
      expect(all[4]).toHaveTextContent("Someone accepted your friend request");
      expect(within(panel).queryByTestId(inboxTestid.older)).toBeNull();
    },
    TEST_MS,
  );

  it(
    "R4039001 opening the panel marks the feed read up to the newest row shown, and the bell's dot shows only with no badge",
    async () => {
      signIn("tok-feed");
      const state = world({ feed: [row(4, "dailyChallenge", { read: false }), row(3, "lobbyInvite", { read: false })], unread: 2 });
      const server = serve(state);
      shell();
      const bell = await screen.findByTestId(inboxTestid.bell, undefined, SOON);
      const dot = await screen.findByTestId(inboxTestid.dot, undefined, SOON);
      expect(bell).toContainElement(dot);
      expect(screen.queryByTestId(inboxTestid.badge)).toBeNull();
      expect(bell).toHaveAttribute("aria-label", "Inbox, new notifications");

      await openPanel();
      await waitFor(() => {
        expect(server.to("POST", "/api/notifications/read")).toHaveLength(1);
      }, SOON);
      expect(server.to("POST", "/api/notifications/read")[0]?.body).toEqual({ upTo: 4 });
      await waitFor(() => {
        expect(screen.queryByTestId(inboxTestid.dot)).toBeNull();
      }, SOON);
      expect(bell).toHaveAttribute("aria-label", "Inbox");
    },
    TEST_MS,
  );

  it(
    "R4039001 opening the panel marks an older unread row below a page its acts already read",
    async () => {
      signIn("tok-feed");
      // R4233000: the acts the rows are about marked 5, 4 and 3 read; 2, older than the page, is not.
      const state = world({ feed: [row(5, "dailyMove"), row(4, "dailyEnded"), row(3, "friendRequest"), row(2, "lobbyInvite", { read: false })], unread: 1 });
      const server = serve(state);
      shell();
      await screen.findByTestId(inboxTestid.dot, undefined, SOON);

      await openPanel();
      await waitFor(() => {
        expect(server.to("POST", "/api/notifications/read")).toHaveLength(1);
      }, SOON);
      expect(server.to("POST", "/api/notifications/read")[0]?.body).toEqual({ upTo: 5 });
      await waitFor(() => {
        expect(screen.queryByTestId(inboxTestid.dot)).toBeNull();
      }, SOON);
    },
    TEST_MS,
  );

  it(
    "R4039001 a mark that fails is sent again at the next opening",
    async () => {
      signIn("tok-feed");
      const state = world({ feed: [row(4, "dailyChallenge", { read: false })], unread: 1, markFails: 1 });
      const server = serve(state);
      shell();
      await screen.findByTestId(inboxTestid.dot, undefined, SOON);
      await openPanel();
      await waitFor(() => {
        expect(server.to("POST", "/api/notifications/read")).toHaveLength(1);
      }, SOON);
      fireEvent.click(screen.getByTestId(inboxTestid.close));
      await waitFor(() => {
        expect(screen.queryByTestId(inboxTestid.panel)).toBeNull();
      }, SOON);
      expect(state.unread, "the failed mark left the row unread at the server").toBe(1);
      expect(screen.getByTestId(inboxTestid.dot)).toBeInTheDocument();

      await openPanel();
      await waitFor(() => {
        expect(server.to("POST", "/api/notifications/read")).toHaveLength(2);
      }, SOON);
      expect(server.to("POST", "/api/notifications/read")[1]?.body).toEqual({ upTo: 4 });
      await waitFor(() => {
        expect(screen.queryByTestId(inboxTestid.dot)).toBeNull();
      }, SOON);
    },
    TEST_MS,
  );

  it(
    "R4039001 a row pushed while the panel is open reads the page again and marks it",
    async () => {
      const fake = fakeSockets();
      setSocialSocketFactory(fake.factory);
      try {
        signIn("tok-feed");
        const state = world({ feed: [row(3, "friendAccepted")] });
        const server = serve(state);
        shell();
        const panel = await openPanel();
        await waitFor(() => {
          expect(recentRows(panel)).toHaveLength(1);
        }, SOON);
        expect(server.to("POST", "/api/notifications/read")).toHaveLength(0);
        const socket: FakeSocket = must(fake.sockets.at(-1), "the tab's social socket");
        socket.open();

        const pushed = row(4, "dailyMove", { read: false });
        state.feed = [pushed, ...state.feed];
        state.unread = 1;
        socket.deliver({ type: "notification", notification: pushed });
        await waitFor(() => {
          expect(recentRows(panel)).toHaveLength(2);
        }, SOON);
        await waitFor(() => {
          expect(server.to("POST", "/api/notifications/read")).toHaveLength(1);
        }, SOON);
        expect(server.to("POST", "/api/notifications/read")[0]?.body).toEqual({ upTo: 4 });
        expect(state.unread).toBe(0);
      } finally {
        setSocialSocketFactory(null);
      }
    },
    TEST_MS,
  );

  it(
    "R4039001 reopening after more than a page of news shows an unbroken list",
    async () => {
      signIn("tok-feed");
      const state = world({
        feed: [row(9, "dailyMove"), row(8, "friendRequest"), row(7, "replayShared"), row(6, "dailyEnded"), row(5, "friendAccepted")],
      });
      const server = serve(state);
      shell();
      let panel = await openPanel();
      await waitFor(() => {
        expect(recentRows(panel)).toHaveLength(PAGE);
      }, SOON);
      expect(recentRows(panel).map((each) => each.getAttribute("data-kind"))).toEqual(["dailyMove", "friendRequest", "replayShared"]);
      fireEvent.click(within(panel).getByTestId(inboxTestid.close));
      await waitFor(() => {
        expect(screen.queryByTestId(inboxTestid.panel)).toBeNull();
      }, SOON);

      // Four new rows arrive: more than the page of three the reopen reads.
      state.feed = [
        row(13, "lobbyInvite", { read: false }),
        row(12, "dailyChallenge", { read: false }),
        row(11, "dailyAnswered", { read: false }),
        row(10, "dailyEnded", { read: false }),
        ...state.feed,
      ];
      state.unread = 4;
      panel = await openPanel();
      await waitFor(() => {
        expect(recentRows(panel)).toHaveLength(PAGE);
      }, SOON);
      // The held rows do not join the page: row 10 would vanish between them.
      expect(recentRows(panel).map((each) => each.getAttribute("data-kind"))).toEqual(["lobbyInvite", "dailyChallenge", "dailyAnswered"]);

      fireEvent.click(within(panel).getByTestId(inboxTestid.older));
      await waitFor(() => {
        expect(recentRows(panel)).toHaveLength(2 * PAGE);
      }, SOON);
      expect(server.to("GET", "/api/notifications").at(-1)?.query.get("before")).toBe("11");
      expect(recentRows(panel).map((each) => each.getAttribute("data-kind"))).toEqual([
        "lobbyInvite",
        "dailyChallenge",
        "dailyAnswered",
        "dailyEnded",
        "dailyMove",
        "friendRequest",
      ]);

      fireEvent.click(within(panel).getByTestId(inboxTestid.older));
      await waitFor(() => {
        expect(recentRows(panel)).toHaveLength(9);
      }, SOON);
      expect(server.to("GET", "/api/notifications").at(-1)?.query.get("before")).toBe("8");
      expect(recentRows(panel).map((each) => each.getAttribute("data-kind"))).toEqual([
        "lobbyInvite",
        "dailyChallenge",
        "dailyAnswered",
        "dailyEnded",
        "dailyMove",
        "friendRequest",
        "replayShared",
        "dailyEnded",
        "friendAccepted",
      ]);
      expect(within(panel).queryByTestId(inboxTestid.older)).toBeNull();
    },
    TEST_MS,
  );

  it(
    "R4039001 reopening when the page reaches the held rows keeps them",
    async () => {
      signIn("tok-feed");
      const state = world({
        feed: [row(9, "dailyMove"), row(8, "friendRequest"), row(7, "replayShared"), row(6, "dailyEnded"), row(5, "friendAccepted")],
      });
      serve(state);
      shell();
      let panel = await openPanel();
      await waitFor(() => {
        expect(recentRows(panel)).toHaveLength(PAGE);
      }, SOON);
      fireEvent.click(within(panel).getByTestId(inboxTestid.older));
      await waitFor(() => {
        expect(recentRows(panel)).toHaveLength(5);
      }, SOON);
      fireEvent.click(within(panel).getByTestId(inboxTestid.close));
      await waitFor(() => {
        expect(screen.queryByTestId(inboxTestid.panel)).toBeNull();
      }, SOON);

      // One new row arrives: the page overlaps the held rows.
      state.feed = [row(10, "lobbyInvite"), ...state.feed];
      panel = await openPanel();
      await waitFor(() => {
        expect(recentRows(panel)).toHaveLength(6);
      }, SOON);
      expect(recentRows(panel).map((each) => each.getAttribute("data-kind"))).toEqual([
        "lobbyInvite",
        "dailyMove",
        "friendRequest",
        "replayShared",
        "dailyEnded",
        "friendAccepted",
      ]);
      expect(within(panel).queryByTestId(inboxTestid.older)).toBeNull();
    },
    TEST_MS,
  );

  it(
    "R4039001 a badge takes the dot's place, and a page with nothing unread sends no mark",
    async () => {
      signIn("tok-feed");
      const server = serve(world({ feed: [row(2, "replayShared")], unread: 1, challenge: true }));
      shell();
      expect(await screen.findByTestId(inboxTestid.badge, undefined, SOON)).toHaveTextContent("1");
      expect(screen.queryByTestId(inboxTestid.dot)).toBeNull();
      const panel = await openPanel();
      await waitFor(() => {
        expect(recentRows(panel)).toHaveLength(1);
      }, SOON);
      expect(server.to("POST", "/api/notifications/read")).toHaveLength(0);
    },
    TEST_MS,
  );

  it(
    "R4039001 an empty feed says so, and a row's Open goes where it happened and closes the panel",
    async () => {
      signIn("tok-feed");
      const state = world();
      serve(state);
      shell();
      let panel = await openPanel();
      expect(await within(panel).findByTestId(inboxTestid.recentEmpty, undefined, SOON)).toHaveTextContent("Nothing yet.");
      fireEvent.click(within(panel).getByTestId(inboxTestid.close));
      await waitFor(() => {
        expect(screen.queryByTestId(inboxTestid.panel)).toBeNull();
      }, SOON);

      state.feed = [row(1, "dailyMove", { subject: "m-7" })];
      panel = await openPanel();
      const [only] = await within(panel).findAllByTestId(inboxTestid.recentRow, undefined, SOON);
      fireEvent.click(within(only as HTMLElement).getByTestId(inboxTestid.recentOpen));
      expect(window.location.pathname).toBe("/daily/m-7");
      await waitFor(() => {
        expect(screen.queryByTestId(inboxTestid.panel)).toBeNull();
      }, SOON);
    },
    TEST_MS,
  );

  it(
    "R4039001 a failed read keeps the rows shown and says so under Recent, never in the panel's alert",
    async () => {
      signIn("tok-feed");
      const state = world({ feed: [row(3, "friendAccepted")] });
      serve(state);
      shell();
      let panel = await openPanel();
      await waitFor(() => {
        expect(recentRows(panel)).toHaveLength(1);
      }, SOON);
      fireEvent.click(within(panel).getByTestId(inboxTestid.close));
      await waitFor(() => {
        expect(screen.queryByTestId(inboxTestid.panel)).toBeNull();
      }, SOON);

      state.failing = true;
      panel = await openPanel();
      expect(await within(panel).findByTestId(inboxTestid.recentError, undefined, SOON)).toHaveTextContent("The notifications are out of reach.");
      expect(recentRows(panel)).toHaveLength(1);
      expect(within(panel).queryByTestId(inboxTestid.error)).toBeNull();
    },
    TEST_MS,
  );
});

describe("R4039001 the inbox's Show older", () => {
  it(
    "R4039001 Show older is disabled and reads Loading… while its page is out",
    async () => {
      signIn("tok-feed");
      const state = world({ feed: rows(5, 1), holdOlder: true });
      const server = serve(state);
      shell();
      const panel = await openPanel();
      await shows(panel, PAGE);
      const older = within(panel).getByTestId(inboxTestid.older);
      expect(older).toBeEnabled();

      fireEvent.click(older);
      expect(older).toBeDisabled();
      expect(older).toHaveTextContent("Loading…");
      await held(state, 1);
      fireEvent.click(older);
      await release(state, 0);
      await shows(panel, 5);
      expect(olderReads(server)).toEqual(["3"]);
      expect(within(panel).queryByTestId(inboxTestid.older)).toBeNull();
    },
    TEST_MS,
  );

  it(
    "R4039001 a failed older page keeps the rows, says so after the last row, and Try again reads that page",
    async () => {
      signIn("tok-feed");
      const state = world({ feed: rows(5, 1), failingOlder: true });
      const server = serve(state);
      shell();
      const panel = await openPanel();
      await shows(panel, PAGE);

      fireEvent.click(within(panel).getByTestId(inboxTestid.older));
      const failure = await within(panel).findByTestId(inboxTestid.olderError, undefined, SOON);
      expect(failure).toHaveTextContent("Your recent activity didn't load.");
      expect(failure).toHaveTextContent("The notifications are out of reach.");
      expect(within(panel).getByRole("alert")).toContainElement(failure);
      expect(recentRows(panel)).toHaveLength(PAGE);
      const last = must(recentRows(panel).at(-1), "the last row");
      expect(last.compareDocumentPosition(failure) & Node.DOCUMENT_POSITION_FOLLOWING, "the failure follows the last row").toBeTruthy();
      expect(within(panel).queryByTestId(inboxTestid.recentError)).toBeNull();
      expect(within(panel).queryByTestId(inboxTestid.older)).toBeNull();

      state.failingOlder = false;
      state.holdOlder = true;
      fireEvent.click(within(panel).getByTestId(inboxTestid.olderRetry));
      expect(within(panel).getByTestId(inboxTestid.older)).toHaveTextContent("Loading…");
      expect(within(panel).queryByTestId(inboxTestid.olderError)).toBeNull();
      await held(state, 1);
      await release(state, 0);
      await shows(panel, 5);
      expect(olderReads(server)).toEqual(["3", "3"]);
      expect(within(panel).queryByTestId(inboxTestid.olderError)).toBeNull();
    },
    TEST_MS,
  );

  it(
    "R4039001 a failed newest page says so at the top, and its Try again reads the newest page",
    async () => {
      signIn("tok-feed");
      const state = world({ feed: rows(5, 1) });
      const server = serve(state);
      shell();
      let panel = await openPanel();
      await shows(panel, PAGE);
      await closePanel();

      state.failing = true;
      panel = await openPanel();
      const failure = await within(panel).findByTestId(inboxTestid.recentError, undefined, SOON);
      const first = must(recentRows(panel)[0], "the first row");
      expect(failure.compareDocumentPosition(first) & Node.DOCUMENT_POSITION_FOLLOWING, "the failure precedes the first row").toBeTruthy();

      // An older page that joins says nothing of the newest page's failure, which still stands.
      state.failing = false;
      fireEvent.click(within(panel).getByTestId(inboxTestid.older));
      await shows(panel, 5);
      expect(within(panel).getByTestId(inboxTestid.recentError)).toBeInTheDocument();

      fireEvent.click(within(panel).getByTestId(inboxTestid.recentRetry));
      await waitFor(() => {
        expect(within(panel).queryByTestId(inboxTestid.recentError)).toBeNull();
      }, SOON);
      expect(server.to("GET", "/api/notifications").at(-1)?.query.get("before")).toBeNull();
    },
    TEST_MS,
  );

  it(
    "R4039001 a push that moves the list while an older page is out ends the wait and drops the answer",
    async () => {
      const fake = fakeSockets();
      setSocialSocketFactory(fake.factory);
      signIn("tok-feed");
      const state = world({ feed: rows(5, 1), holdOlder: true });
      serve(state);
      shell();
      const panel = await openPanel();
      await shows(panel, PAGE);
      const push = pushSocket(state, fake);
      const ids = (): string[] => recentRows(panel).map((each) => each.textContent ?? "");
      const older = (): HTMLElement => within(panel).getByTestId(inboxTestid.older);

      // The held page joins nothing, and its failure says nothing: the place it read is gone either way.
      for (const [newest, answer] of [
        [9, undefined],
        [13, unreachable()],
      ] as const) {
        fireEvent.click(older());
        await held(state, state.held.length + 1);
        push(rows(newest, newest - 3).map((each) => ({ ...each, kind: "friendRequest" })));
        await waitFor(() => {
          expect(ids().join()).toContain("sent you a friend request");
        }, SOON);
        await release(state, state.held.length - 1, answer);
        expect(older()).toBeEnabled();
        expect(older()).toHaveTextContent("Show older");
        expect(recentRows(panel)).toHaveLength(PAGE);
        expect(recentRows(panel).every((each) => each.getAttribute("data-kind") === "friendRequest")).toBe(true);
        expect(within(panel).queryByTestId(inboxTestid.olderError)).toBeNull();
      }
    },
    TEST_MS,
  );

  it(
    "R4039001 a push that leaves the place alone keeps the wait, and the older rows still join",
    async () => {
      const fake = fakeSockets();
      setSocialSocketFactory(fake.factory);
      signIn("tok-feed");
      const state = world({ feed: rows(9, 1) });
      const server = serve(state);
      shell();
      const panel = await openPanel();
      await shows(panel, PAGE);
      fireEvent.click(within(panel).getByTestId(inboxTestid.older));
      await shows(panel, 2 * PAGE);
      const push = pushSocket(state, fake);

      state.holdOlder = true;
      fireEvent.click(within(panel).getByTestId(inboxTestid.older));
      await held(state, 1);
      push(rows(10, 10));
      await shows(panel, 2 * PAGE + 1);
      expect(within(panel).getByTestId(inboxTestid.older)).toBeDisabled();
      expect(within(panel).getByTestId(inboxTestid.older)).toHaveTextContent("Loading…");

      await release(state, 0);
      await shows(panel, 10);
      expect(olderReads(server)).toEqual(["7", "4"]);
    },
    TEST_MS,
  );

  it(
    "R4039001 an older page's failure that arrives while the newest page is out stays when the place does",
    async () => {
      const fake = fakeSockets();
      setSocialSocketFactory(fake.factory);
      signIn("tok-feed");
      const state = world({ feed: rows(5, 1), holdOlder: true });
      serve(state);
      shell();
      const panel = await openPanel();
      await shows(panel, PAGE);
      const push = pushSocket(state, fake);

      fireEvent.click(within(panel).getByTestId(inboxTestid.older));
      await held(state, 1);
      state.holdNewest = true;
      push(rows(6, 6));
      await held(state, 2);
      await release(state, 0, unreachable());
      expect(within(panel).getByTestId(inboxTestid.olderError)).toBeInTheDocument();
      await release(state, 1);
      await shows(panel, PAGE + 1);
      expect(within(panel).getByTestId(inboxTestid.olderError)).toBeInTheDocument();
    },
    TEST_MS,
  );

  it(
    "R4039001 a new read of the newest page clears an older page's failure",
    async () => {
      signIn("tok-feed");
      const state = world({ feed: rows(5, 1), failingOlder: true });
      serve(state);
      shell();
      let panel = await openPanel();
      await shows(panel, PAGE);
      fireEvent.click(within(panel).getByTestId(inboxTestid.older));
      await within(panel).findByTestId(inboxTestid.olderError, undefined, SOON);
      await closePanel();

      panel = await openPanel();
      expect(await within(panel).findByTestId(inboxTestid.older, undefined, SOON)).toBeEnabled();
      expect(within(panel).queryByTestId(inboxTestid.olderError)).toBeNull();
    },
    TEST_MS,
  );

  it(
    "R4039001 another account's older page neither ends this account's wait nor joins its rows",
    async () => {
      signIn("tok-feed");
      const state = world({ feed: rows(5, 1), holdOlder: true });
      serve(state);
      shell();
      let panel = await openPanel();
      await shows(panel, PAGE);
      fireEvent.click(within(panel).getByTestId(inboxTestid.older));
      await held(state, 1);
      await closePanel();

      signIn("tok-other");
      state.feed = rows(25, 21);
      panel = await openPanel();
      await shows(panel, PAGE);
      fireEvent.click(within(panel).getByTestId(inboxTestid.older));
      await held(state, 2);

      await release(state, 0);
      expect(within(panel).getByTestId(inboxTestid.older)).toBeDisabled();
      expect(within(panel).getByTestId(inboxTestid.older)).toHaveTextContent("Loading…");
      expect(recentRows(panel)).toHaveLength(PAGE);

      await release(state, 1);
      await shows(panel, 5);
    },
    TEST_MS,
  );

  it(
    "R4039001 an older page's wait and failure read in Chinese",
    async () => {
      await setLocale("zh-CN");
      signIn("tok-feed");
      const state = world({ feed: rows(5, 1), holdOlder: true });
      serve(state);
      shell();
      const panel = await openPanel();
      await shows(panel, PAGE);
      fireEvent.click(within(panel).getByTestId(inboxTestid.older));
      expect(within(panel).getByTestId(inboxTestid.older)).toHaveTextContent("加载中…");
      await held(state, 1);
      await release(state, 0, unreachable());
      expect(within(panel).getByTestId(inboxTestid.olderError)).toHaveTextContent("你的最近动态未能加载。");
    },
    TEST_MS,
  );
});

describe("#7860 a bot token's standing in the feed", () => {
  it(
    "R7860019 a botStanding row renders its token and standing",
    async () => {
      signIn("tok-feed");
      const standing = (id: number, payload: Record<string, unknown>): FeedNotification =>
        row(id, "botStanding", { actor: null, subject: "tok-7", payload: { tokenId: "tok-7", tokenName: "Night Owl", reasons: [], ...payload } });
      serve(
        world({
          feed: [standing(3, { standing: "throttled" }), standing(2, { standing: "good" }), standing(1, { standing: "banished" })],
        }),
      );
      shell();
      const panel = await openPanel();
      await waitFor(() => {
        expect(recentRows(panel)).toHaveLength(3);
      }, SOON);
      const [throttled, good, unknown] = recentRows(panel);
      const first = must(throttled, "the throttled row");
      expect(first).toHaveAttribute("data-kind", "botStanding");
      expect(first).toHaveTextContent("Your bot token “Night Owl” is now throttled.");
      expect(first.textContent, "no actor's name is drawn").not.toContain("Someone");
      expect(good).toHaveTextContent("Your bot token “Night Owl” is now in good standing.");
      expect(unknown).toHaveTextContent("Your bot token “Night Owl” changed standing.");
      // #7863, live since #7865: the bots page shows each token's standing, and the row opens it.
      fireEvent.click(within(first).getByTestId(inboxTestid.recentOpen));
      expect(window.location.pathname).toBe(paths.accountBots);

      const bare = row(4, "botStanding", { actor: null, payload: { standing: "disabled" } });
      expect(feedLine(bare)).toBe("Your bot token's standing changed.");
      expect(feedPath(bare)).toBe(paths.accountBots);
      // A name that holds the actor's placeholder is the token's, drawn as it reads.
      expect(feedLine(standing(5, { tokenName: "{name}", standing: "suspended" }))).toBe("Your bot token “{name}” is now suspended.");
    },
    TEST_MS,
  );
});

describe("R4039001 a row in words and where it opens", () => {
  it("R4039001 each kind says what happened, with the actor's name, and opens where it happened", () => {
    const cases: [FeedNotification, string, string | null][] = [
      [row(1, "dailyMove", { subject: "m-1" }), "Your move against Ann#2", "/daily/m-1"],
      [row(2, "dailyEnded", { subject: "m-2", payload: { outcome: "win", reason: "concede" } }), "Your daily game with Ann#2 ended: you won", "/daily/m-2"],
      [row(3, "dailyEnded", { subject: "m-3", payload: { outcome: "loss", reason: "disconnect" } }), "Your daily game with Ann#2 ended: you lost on time", "/daily/m-3"],
      [row(4, "dailyEnded", { subject: "m-4", payload: { outcome: "loss", reason: "heroDeath" } }), "Your daily game with Ann#2 ended: you lost", "/daily/m-4"],
      [row(5, "dailyEnded", { subject: "m-5", payload: { outcome: "draw", reason: "heroDeath" } }), "Your daily game with Ann#2 ended: it was a draw", "/daily/m-5"],
      [row(6, "dailyChallenge", { payload: { mode: "random", perMoveDays: 3 } }), "Ann#2 challenged you to a daily game", "/daily"],
      [row(7, "dailyAnswered", { payload: { answer: "accepted", matchId: "m-8" } }), "Ann#2 accepted your daily challenge", "/daily/m-8"],
      [row(8, "dailyAnswered", { payload: { answer: "declined" } }), "Ann#2 declined your daily challenge", "/daily"],
      [row(9, "friendRequest"), "Ann#2 sent you a friend request", "/together?section=requests"],
      [row(10, "friendAccepted"), "Ann#2 accepted your friend request", "/together?section=friends"],
      [row(11, "lobbyInvite", { subject: "K7Q2XM", payload: { format: "duel" } }), "Ann#2 invited you to their lobby", "/lobby/K7Q2XM"],
      [row(12, "replayShared", { subject: "m-12" }), "Ann#2 shared a replay with you", "/together?section=shared&replay=m-12"],
      [row(13, "friendRequest", { actor: null }), "Someone sent you a friend request", "/together?section=requests"],
    ];
    for (const [each, line, path] of cases) {
      expect(feedLine(each), each.kind).toBe(line);
      expect(feedPath(each), each.kind).toBe(path);
    }
  });
});

describe("notification read mark states 6533", () => {
  it(
    "R6015000 a row pushed while the panel's last page read is still out reads the page again by itself and marks up to that row",
    async () => {
      const fake = fakeSockets();
      setSocialSocketFactory(fake.factory);
      try {
        signIn("tok-feed");
        const state = world({ feed: [row(3, "friendAccepted")] });
        const server = serve(state);
        // The next page read is answered as the server had it when it was sent, but held until released.
        const answered = globalThis.fetch;
        let holding = false;
        let release: () => Promise<Response> = () => Promise.reject(new Error("no read held"));
        vi.stubGlobal("fetch", (input: string, init?: RequestInit) => {
          const reply = answered(input, init);
          const read = (init?.method ?? "GET") === "GET" && new URL(input, "http://localhost").pathname === "/api/notifications";
          if (!holding || !read) return reply;
          holding = false;
          return new Promise<Response>((resolve) => {
            release = () => {
              resolve(reply);
              return reply;
            };
          });
        });
        shell();
        const panel = await openPanel();
        await waitFor(() => {
          expect(recentRows(panel)).toHaveLength(1);
        }, SOON);
        const socket: FakeSocket = must(fake.sockets.at(-1), "the tab's social socket");
        socket.open();
        const reads = (): number => server.to("GET", "/api/notifications").length;
        const before = reads();

        holding = true;
        const first = row(4, "dailyMove", { read: false });
        state.feed = [first, ...state.feed];
        state.unread = 1;
        socket.deliver({ type: "notification", notification: first });
        await waitFor(() => {
          expect(reads(), "the first push's read is out, held").toBe(before + 1);
        }, SOON);

        const second = row(5, "dailyMove", { read: false, subject: "s-other" });
        state.feed = [second, ...state.feed];
        state.unread = 2;
        socket.deliver({ type: "notification", notification: second });
        await waitFor(() => {
          expect(recentRows(panel), "the second push's read is its own, never the held one").toHaveLength(3);
        }, SOON);
        expect(reads()).toBe(before + 2);
        await waitFor(() => {
          expect(server.to("POST", "/api/notifications/read")).toHaveLength(1);
        }, SOON);
        expect(server.to("POST", "/api/notifications/read")[0]?.body).toEqual({ upTo: 5 });
        expect(state.unread).toBe(0);

        // The held answer, older than the one shown, is dropped: no row goes and no second mark is sent.
        await act(async () => {
          await release();
          for (let turn = 0; turn < 20; turn += 1) await Promise.resolve();
        });
        expect(recentRows(panel)).toHaveLength(3);
        expect(server.to("POST", "/api/notifications/read")).toHaveLength(1);
      } finally {
        setSocialSocketFactory(null);
      }
    },
    TEST_MS,
  );
});

describe("R9596000 a row whose player is gone", () => {
  it("R9596000 its sentence and the word for the player read in one language", () => {
    expectOneLanguage({ "{name} sent you a friend request": "{name} te envió una solicitud", Someone: "Alguien" }, () =>
      feedLine(row(1, "friendRequest", { actor: null })),
    );
  });
});
