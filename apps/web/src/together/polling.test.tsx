// #936 review (finding 8): how often the social screens ask the server again. The friends list is the
// social layer's dearest read, so off its screen it is read only while the friends panel is open
// (#1831); an open conversation keeps CHAT_POLL_MS (`ChatPanel.test.tsx`). R3214000: while the tab's
// social socket is live the poll sends nothing, and a push stands in for it. R3576000: a tab hidden for
// HIDDEN_QUIET_MS lets its socket go, so the server can sleep.
// The server is a stubbed `fetch` (`test/stubServer.ts`), the social socket a fake one
// (`test/fakeSocket.ts`), and time is vitest's fake clock.

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { CHAT_POLL_MS, MATCH_FOUND_NAV_DELAY_MS, PRESENCE_HEARTBEAT_MS } from "@jackioh/server-config";

import { RECONNECT_DELAYS_MS, RECONNECT_JITTER } from "../game/net.ts";
import { rememberRead, writeEpoch } from "../net/readCache.ts";
import { E2E_SESSION_STORAGE_KEY } from "../net/session.ts";
import { FRIENDS_PATH, type Challenge, type Friend } from "../net/social.ts";
import { tokenFromProtocols } from "../net/socketProtocols.ts";
import { fakeSockets, type FakeSocket } from "../test/fakeSocket.ts";
import { settle } from "../test/settle.ts";
import { resetVisibility, setVisibility } from "../test/setup.ts";
import { must, stubServer, type StubServer } from "../test/stubServer.ts";
import { ChallengeToast } from "./ChallengeToast.tsx";
import { FRIENDS_POLL_MS, HIDDEN_QUIET_MS, IDLE_QUIET_MS, SOCIAL_POLL_MS } from "./config.ts";
import { followChallenge, stopFollowingChallenge } from "./follow.ts";
import { FriendsButton } from "./FriendsButton.tsx";
import { friendsDrawerChunk } from "./friendsDrawerChunk.ts";
import { setSocialSocketFactory } from "./socialSocket.ts";
import { TogetherRoute } from "./TogetherRoute.tsx";
import { challengeToastTestid, friendsTestid, togetherTestid } from "./testids.ts";

const ANN: Friend = {
  profileId: "f-ann",
  username: "Ann#2",
  status: "online",
  matchId: null,
  watchable: false,
  since: "2026-10-01T00:00:00.000Z",
};

/** R3205000: a challenge this account sent, as `ChallengeToast.test.tsx` has one. */
const OUTGOING: Challenge = {
  challengeId: "ch-2",
  from: { profileId: "profile-1", username: "Me#1" },
  to: { profileId: "f-bob", username: "Bob#3" },
  roomCode: "MNP567",
  mode: "bo1",
  expiresAt: "2099-01-01T00:00:00.000Z",
};

/** R3214000: a challenge a friend sent, pushed over the social socket. */
const INCOMING: Challenge = {
  challengeId: "ch-1",
  from: { profileId: "f-ann", username: "Ann#2" },
  to: { profileId: "profile-1", username: "Me#1" },
  roomCode: "HJK234",
  mode: "bo1",
  expiresAt: "2099-01-01T00:00:00.000Z",
};

type Challenges = { incoming: Challenge[]; outgoing: Challenge[] };

function serve(
  challenges: () => Challenges = () => ({ incoming: [], outgoing: [] }),
  currentMatchId: () => string | null = () => null,
): StubServer {
  return stubServer((call) => {
    const { method, path } = call;
    if (path === "/api/auth/me") {
      return {
        status: 200,
        body: {
          profile: { id: "profile-1", status: "active" },
          needsInviteCode: false,
          emailVerified: true,
          currentMatchId: currentMatchId(),
          email: null,
        },
      };
    }
    if (method === "GET" && path === "/api/friends") {
      return { status: 200, body: { friends: [ANN], incoming: [], outgoing: [], blocked: [] } };
    }
    if (method === "GET" && path === "/api/social") return { status: 200, body: { ...challenges(), unread: {} } };
    if (method === "GET" && path === "/api/replays/shared") return { status: 200, body: { shared: [] } };
    if (method === "GET" && path === "/api/duos/live") return { status: 200, body: { matchId: null } };
    if (method === "GET" && path === "/api/decks") {
      return { status: 200, body: { catalogVersion: "v1", decks: [], trios: [], limits: { decks: 20, trios: 10, nameLength: 40 } } };
    }
    if (method === "GET" && path === "/api/catalog") return { status: 200, body: { version: "v1", defs: {} } };
    if (method === "POST" && path === "/api/presence") return { status: 204 };
    return undefined;
  });
}

/** How many times each social read was made so far: the friends list, and the social poll's one read (R3210000). */
function reads(server: StubServer): { friends: number; social: number } {
  return {
    friends: server.to("GET", "/api/friends").length,
    social: server.to("GET", "/api/social").length,
  };
}

beforeEach(() => {
  window.localStorage.clear();
  window.localStorage.setItem(E2E_SESSION_STORAGE_KEY, JSON.stringify({ accessToken: "tok-polling" }));
  vi.useFakeTimers();
});

afterEach(() => {
  cleanup();
  resetVisibility();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  window.localStorage.clear();
});

describe("#936 the social reads' cadences", () => {
  it("the friends list is read once a heartbeat, and the challenges and unread counts each social poll", () => {
    expect(FRIENDS_POLL_MS).toBe(PRESENCE_HEARTBEAT_MS);
    expect(SOCIAL_POLL_MS).toBeGreaterThan(CHAT_POLL_MS);
    expect(SOCIAL_POLL_MS).toBeLessThan(FRIENDS_POLL_MS);
  });

  it("Play together reads its friends list again only every FRIENDS_POLL_MS, not at the chat's pace", async () => {
    const server = serve();
    render(<TogetherRoute />);
    await settle({ advance: 0 });
    const first = reads(server);
    expect(first.friends).toBe(1);
    expect(first.social).toBeGreaterThan(0);

    await settle({ advance: SOCIAL_POLL_MS });
    const second = reads(server);
    expect(second.friends, "not again within a social poll").toBe(first.friends);
    expect(second.social).toBeGreaterThan(first.social);

    await settle({ advance: FRIENDS_POLL_MS - SOCIAL_POLL_MS });
    expect(reads(server).friends).toBe(first.friends + 1);
  });

  it("#1831 a friends button reads the friends list only while its panel is open", async () => {
    const server = serve();
    render(
      <>
        <ChallengeToast />
        <FriendsButton placement="game" />
      </>,
    );
    await settle({ advance: 0 });
    const closed = reads(server);
    expect(closed.social).toBe(1);
    expect(screen.getByTestId(friendsTestid.button)).toBeInTheDocument();

    await settle({ advance: FRIENDS_POLL_MS * 2 });
    expect(reads(server).friends, "a board being played asks for no friends list").toBe(0);
    expect(reads(server).social).toBe(closed.social + Math.floor((FRIENDS_POLL_MS * 2) / SOCIAL_POLL_MS));

    // #4444: the drawer arrives in its own chunk; warmed here so the cadence below measures the
    // reads, not the code's arrival.
    await friendsDrawerChunk.load();
    fireEvent.click(screen.getByTestId(friendsTestid.button));
    await settle({ advance: 0 });
    expect(reads(server).friends).toBe(1);
    await settle({ advance: SOCIAL_POLL_MS });
    expect(reads(server).friends, "the open panel keeps the heartbeat's pace").toBe(1);
    await settle({ advance: FRIENDS_POLL_MS - SOCIAL_POLL_MS });
    expect(reads(server).friends).toBe(2);

    fireEvent.click(screen.getByTestId(friendsTestid.close));
    expect(screen.queryByTestId(friendsTestid.panel)).toBeNull();
    await settle({ advance: FRIENDS_POLL_MS * 2 });
    expect(reads(server).friends, "closed again, the list is not read").toBe(2);
  });

  it("#1831 the toast and Play together share one social read per SOCIAL_POLL_MS", async () => {
    const server = serve();
    render(
      <>
        <ChallengeToast />
        <TogetherRoute />
      </>,
    );
    await settle({ advance: 0 });
    expect(reads(server)).toMatchObject({ social: 1 });

    await settle({ advance: SOCIAL_POLL_MS });
    expect(reads(server)).toMatchObject({ social: 2 });
  });

  it("R3210000 the social poll sends one request a tick and neither of the two reads it replaced", async () => {
    const server = serve();
    render(
      <>
        <ChallengeToast />
        <TogetherRoute />
      </>,
    );
    await settle({ advance: 0 });
    expect(reads(server).social).toBe(1);
    expect(server.to("GET", "/api/challenges")).toHaveLength(0);
    expect(server.to("GET", "/api/chat/unread")).toHaveLength(0);

    await settle({ advance: SOCIAL_POLL_MS });
    expect(reads(server).social).toBe(2);
    expect(server.to("GET", "/api/challenges")).toHaveLength(0);
    expect(server.to("GET", "/api/chat/unread")).toHaveLength(0);
  });

  it("the challenge toast reads the challenges every SOCIAL_POLL_MS, not at the chat's pace", async () => {
    const server = serve();
    render(<ChallengeToast />);
    await settle({ advance: 0 });
    const first = reads(server).social;
    expect(first).toBe(1);

    await settle({ advance: CHAT_POLL_MS });
    expect(reads(server).social).toBe(first);
    await settle({ advance: SOCIAL_POLL_MS - CHAT_POLL_MS });
    expect(reads(server).social).toBe(first + 1);
    expect(reads(server).friends, "the toast never reads the friends list").toBe(0);
  });
});

describe("R2125000 the friends list opens on its last answer", () => {
  it("R2125000 the friends list draws its kept answer at once, then the read's", async () => {
    const kept: Friend = { ...ANN, profileId: "f-kept", username: "Kept#9" };
    rememberRead("tok-polling", FRIENDS_PATH, { friends: [kept], incoming: [], outgoing: [], blocked: [] });
    serve();
    render(<TogetherRoute />);

    expect(screen.getAllByTestId(togetherTestid.friendRow)[0]).toHaveTextContent("Kept");

    await settle({ advance: 0 });
    const rows = screen.getAllByTestId(togetherTestid.friendRow);
    expect(rows).toHaveLength(1);
    expect(rows[0]).toHaveTextContent("Ann");
  });

  it("R2125000 another account's kept friends never draw", async () => {
    const kept: Friend = { ...ANN, profileId: "f-kept", username: "Kept#9" };
    rememberRead("tok-other", FRIENDS_PATH, { friends: [kept], incoming: [], outgoing: [], blocked: [] });
    serve();
    render(<TogetherRoute />);

    expect(screen.queryAllByTestId(togetherTestid.friendRow)).toHaveLength(0);

    await settle({ advance: 0 });
    expect(screen.getAllByTestId(togetherTestid.friendRow)[0]).toHaveTextContent("Ann");
  });
});

describe("R3205000 a hidden tab's social reads", () => {
  it("R3205000 the unread counts and the challenges pause while the tab is hidden and read once when it shows", async () => {
    const server = serve();
    render(<ChallengeToast />);
    await settle({ advance: 0 });
    expect(reads(server)).toMatchObject({ social: 1 });

    setVisibility("hidden");
    await settle({ advance: 3 * SOCIAL_POLL_MS });
    expect(reads(server)).toMatchObject({ social: 1 });

    setVisibility("visible");
    await settle({ advance: 0 });
    expect(reads(server)).toMatchObject({ social: 2 });

    await settle({ advance: SOCIAL_POLL_MS });
    expect(reads(server)).toMatchObject({ social: 3 });
  });

  it("R3205000 Play together's friends list pauses while the tab is hidden and reads once when it shows", async () => {
    const server = serve();
    render(<TogetherRoute />);
    await settle({ advance: 0 });
    expect(reads(server).friends).toBe(1);

    setVisibility("hidden");
    await settle({ advance: 3 * FRIENDS_POLL_MS });
    expect(reads(server).friends).toBe(1);

    setVisibility("visible");
    await settle({ advance: 0 });
    expect(reads(server).friends).toBe(2);

    await settle({ advance: FRIENDS_POLL_MS });
    expect(reads(server).friends).toBe(3);
  });

  it("R3205000 an open friends panel's list pauses while the tab is hidden and reads once when it shows", async () => {
    const server = serve();
    render(
      <>
        <ChallengeToast />
        <FriendsButton placement="game" />
      </>,
    );
    await settle({ advance: 0 });
    // #4444: the drawer arrives in its own chunk; warmed here so the cadence below measures the
    // reads, not the code's arrival.
    await friendsDrawerChunk.load();
    fireEvent.click(screen.getByTestId(friendsTestid.button));
    await settle({ advance: 0 });
    expect(reads(server).friends).toBe(1);

    setVisibility("hidden");
    await settle({ advance: 3 * FRIENDS_POLL_MS });
    expect(reads(server).friends).toBe(1);

    setVisibility("visible");
    await settle({ advance: 0 });
    expect(reads(server).friends).toBe(2);

    await settle({ advance: FRIENDS_POLL_MS });
    expect(reads(server).friends).toBe(3);
  });

  it("R3205000 a challenge of the tab's own keeps the social poll reading while hidden, and it pauses once none is open", async () => {
    let open: Challenges = { incoming: [], outgoing: [OUTGOING] };
    const server = serve(() => open);
    render(<ChallengeToast />);
    await settle({ advance: 0 });
    const first = reads(server).social;

    setVisibility("hidden");
    await settle({ advance: 2 * SOCIAL_POLL_MS });
    expect(reads(server).social, "the room expires and the follow rides this poll").toBe(first + 2);

    open = { incoming: [], outgoing: [] };
    await settle({ advance: SOCIAL_POLL_MS });
    expect(reads(server).social).toBe(first + 3);

    await settle({ advance: 3 * SOCIAL_POLL_MS });
    expect(reads(server).social, "no challenge left open: the poll paused").toBe(first + 3);
  });
});

describe("R3214000 the social socket stands in for the polls", () => {
  let sockets: FakeSocket[] = [];
  const socket = (): FakeSocket => must(sockets.at(-1), "the tab's social socket");
  /** The socket opens and the server sends its first read: it is live. */
  const goLive = async (challenges: Challenges = { incoming: [], outgoing: [] }): Promise<void> => {
    socket().open();
    socket().deliver({ type: "social", ...challenges, unread: {} });
    await settle({ advance: 0 });
  };

  /** The backoff's first step (R1441): it reopens no sooner than the step, and no later than its jitter allows. */
  const firstStepMs = RECONNECT_DELAYS_MS[0] ?? 0;
  const firstStepLatestMs = Math.floor(firstStepMs * (1 + RECONNECT_JITTER));

  beforeEach(() => {
    const fake = fakeSockets();
    sockets = fake.sockets;
    setSocialSocketFactory(fake.factory);
  });

  afterEach(() => {
    setSocialSocketFactory(null);
  });

  it("R3214000 while the connection is up no social poll is sent, and a pushed challenge shows", async () => {
    const server = serve();
    render(<ChallengeToast />);
    await settle({ advance: 0 });
    expect(sockets).toHaveLength(1);
    expect(new URL(socket().url).pathname).toBe("/ws/social");
    expect(tokenFromProtocols(socket().protocols)).toBe("tok-polling");
    const before = reads(server).social;
    expect(screen.queryByTestId(challengeToastTestid.toast)).toBeNull();

    await goLive({ incoming: [INCOMING], outgoing: [] });
    expect(screen.getByTestId(challengeToastTestid.toast)).toHaveAttribute("data-challenge-id", INCOMING.challengeId);

    await settle({ advance: 5 * SOCIAL_POLL_MS });
    expect(reads(server).social).toBe(before);
    expect(server.to("GET", "/api/challenges")).toHaveLength(0);
    expect(server.to("GET", "/api/chat/unread")).toHaveLength(0);

    socket().deliver({ type: "social", incoming: [], outgoing: [], unread: {} });
    await settle({ advance: 0 });
    expect(screen.queryByTestId(challengeToastTestid.toast), "the pushed read took it away").toBeNull();
  });

  it("R6015000 every pushed frame but `social` moves the write count, so a read asked after one never joins a read sent before it", async () => {
    serve();
    render(<ChallengeToast />);
    await settle({ advance: 0 });
    const opened = writeEpoch();
    await goLive();
    socket().deliver({ type: "social", incoming: [], outgoing: [], unread: {} });
    await settle({ advance: 0 });
    expect(writeEpoch(), "a `social` frame is the answer itself, and one comes as every socket opens").toBe(opened);

    const frames = [
      { type: "chat", friendId: ANN.profileId },
      { type: "friends" },
      { type: "lobby", code: "K7Q2XM" },
      { type: "lobbyInvite", code: "K7Q2XM", format: "duel", from: { profileId: ANN.profileId, username: ANN.username } },
      { type: "lobbyInviteGone", code: "K7Q2XM" },
      { type: "notificationGone", kind: "friendRequest", subject: "rq-1" },
    ];
    for (const [sent, frame] of frames.entries()) {
      socket().deliver(frame);
      await settle({ advance: 0 });
      expect(writeEpoch(), `a \`${frame.type}\` frame`).toBe(opened + sent + 1);
    }
  });

  it("R4984001 while a challenge of the tab's own is open the poll reads under a live socket, so a join's one missed read still brings the challenger to the game", async () => {
    let open: Challenges = { incoming: [], outgoing: [OUTGOING] };
    let match: string | null = null;
    const server = serve(
      () => open,
      () => match,
    );
    const from = window.location.pathname;
    window.history.replaceState(null, "", "/replays");
    followChallenge();
    try {
      render(<ChallengeToast />);
      await settle({ advance: 0 });
      await goLive(open);
      const before = reads(server).social;

      // The friend joins: the challenge is gone from the pushed read, but the game the toast asks for
      // is not there yet (a read of `/api/auth/me` from before the join, an answer that failed).
      open = { incoming: [], outgoing: [] };
      socket().deliver({ type: "social", ...open, unread: {} });
      await settle({ advance: 0 });
      expect(window.location.pathname, "no game yet: the tab stays").toBe("/replays");

      match = "m-9";
      await settle({ advance: SOCIAL_POLL_MS });
      expect(reads(server).social, "the follow rides the poll while the socket is live").toBe(before + 1);
      await settle({ advance: MATCH_FOUND_NAV_DELAY_MS });
      expect(window.location.pathname).toBe("/match/m-9");
    } finally {
      stopFollowingChallenge();
      window.history.replaceState(null, "", from);
    }
  });

  it("R3214000 after the connection drops the social poll reads at once and resumes its pace", async () => {
    const server = serve();
    render(<ChallengeToast />);
    await settle({ advance: 0 });
    await goLive();
    await settle({ advance: 2 * SOCIAL_POLL_MS });
    const before = reads(server).social;

    socket().drop(1006);
    await settle({ advance: 0 });
    expect(reads(server).social, "the drop reads at once").toBe(before + 1);
    expect(sockets, "the drop's poll opens no socket before the backoff's first step (R1441)").toHaveLength(1);
    await settle({ advance: firstStepMs - 1 });
    expect(sockets).toHaveLength(1);
    await settle({ advance: firstStepLatestMs - firstStepMs + 1 });
    expect(sockets, "the socket reopened on its backoff").toHaveLength(2);
    await settle({ advance: SOCIAL_POLL_MS - firstStepLatestMs });
    expect(reads(server).social, "then at its pace").toBe(before + 2);

    await goLive();
    await settle({ advance: 3 * SOCIAL_POLL_MS });
    expect(reads(server).social, "live again: no poll").toBe(before + 2);
  });

  it("R3214000 a tab signed out under a mounted poll lets its socket go at the next tick, and opens none", async () => {
    const server = serve();
    render(<ChallengeToast />);
    await settle({ advance: 0 });
    await goLive();
    const first = socket();
    const before = reads(server).social;

    window.localStorage.removeItem(E2E_SESSION_STORAGE_KEY);
    await settle({ advance: SOCIAL_POLL_MS });
    expect(first.closedWith, "the signed-out session's socket is replaced").toEqual({ code: 1000, reason: "session changed" });

    await settle({ advance: 5 * SOCIAL_POLL_MS });
    expect(sockets, "with no token none opens").toHaveLength(1);
    expect(reads(server).social, "and no social read is sent").toBe(before);
  });

  it("R3214000 two screens that poll share one socket, which the last to unmount lets go", async () => {
    serve();
    const toast = render(<ChallengeToast />);
    const together = render(<TogetherRoute />);
    await settle({ advance: 0 });
    expect(sockets, "the second poller opens no socket of its own").toHaveLength(1);
    await goLive();

    toast.unmount();
    await settle({ advance: SOCIAL_POLL_MS });
    expect(socket().closedWith, "one screen still polls: the socket stays").toBeNull();
    together.unmount();
    expect(socket().closedWith, "the last let it go").toEqual({ code: 1000, reason: "leaving" });
    await settle({ advance: 5 * SOCIAL_POLL_MS });
    expect(sockets).toHaveLength(1);
  });

  it("R3214000 a poll's answer that comes after the socket turned live is dropped", async () => {
    const server = serve();
    render(<ChallengeToast />);
    expect(sockets).toHaveLength(1);
    // The mount's read is in flight; the socket turns live with a challenge before it answers.
    socket().open();
    socket().deliver({ type: "social", incoming: [INCOMING], outgoing: [], unread: {} });
    await settle({ advance: 0 });
    expect(reads(server).social, "the mount's read was sent").toBe(1);
    expect(screen.getByTestId(challengeToastTestid.toast), "its empty answer took nothing away").toHaveAttribute("data-challenge-id", INCOMING.challengeId);
  });

  it("R3214000 a renewed session's next tick replaces the socket with one that carries the new token", async () => {
    serve();
    render(<ChallengeToast />);
    await settle({ advance: 0 });
    await goLive();
    const first = socket();

    window.localStorage.setItem(E2E_SESSION_STORAGE_KEY, JSON.stringify({ accessToken: "tok-renewed" }));
    await settle({ advance: SOCIAL_POLL_MS });
    expect(first.closedWith).toEqual({ code: 1000, reason: "session changed" });
    expect(sockets).toHaveLength(2);
    expect(tokenFromProtocols(socket().protocols)).toBe("tok-renewed");
    await settle({ advance: 3 * SOCIAL_POLL_MS });
    expect(sockets, "one replacement, however many ticks").toHaveLength(2);
  });

  it("R3576000 a tab that goes quiet while a drop's step waits opens no socket until it shows", async () => {
    serve();
    render(<ChallengeToast />);
    await settle({ advance: 0 });
    await goLive();

    setVisibility("hidden");
    await settle({ advance: HIDDEN_QUIET_MS - 1 });
    socket().drop(1006);
    await settle({ advance: 1 });
    expect(sockets, "quiet before the drop's step ran").toHaveLength(1);
    await settle({ advance: 10 * firstStepLatestMs });
    expect(sockets, "the quiet tab's step opens nothing").toHaveLength(1);

    setVisibility("visible");
    await settle({ advance: 0 });
    expect(sockets, "shown: a socket opens again").toHaveLength(2);
  });

  it("R3214000 a drop while the tab is hidden reads nothing until it shows (R3205000)", async () => {
    const server = serve();
    render(<ChallengeToast />);
    await settle({ advance: 0 });
    await goLive();
    const before = reads(server).social;

    setVisibility("hidden");
    socket().drop(1006);
    await settle({ advance: 2 * SOCIAL_POLL_MS });
    expect(reads(server).social, "hidden: no read on the drop, nor at the poll's pace").toBe(before);

    setVisibility("visible");
    await settle({ advance: 0 });
    expect(reads(server).social, "shown: one read").toBe(before + 1);
  });

  it("R3214000 a friends push reads the open friends list again", async () => {
    const server = serve();
    render(<TogetherRoute />);
    await settle({ advance: 0 });
    await goLive();
    const before = reads(server).friends;
    expect(before).toBe(1);

    socket().deliver({ type: "friends" });
    await settle({ advance: 0 });
    expect(reads(server).friends).toBe(before + 1);
  });

  it("R3214000 a friends push reads the open friends panel's list again, and a closed panel reads none", async () => {
    const server = serve();
    render(
      <>
        <ChallengeToast />
        <FriendsButton placement="game" />
      </>,
    );
    await settle({ advance: 0 });
    await goLive();
    socket().deliver({ type: "friends" });
    await settle({ advance: 0 });
    expect(reads(server).friends, "closed, the panel reads nothing").toBe(0);

    // #4444: the drawer arrives in its own chunk; warmed here so the reads below measure the
    // panel, not the code's arrival.
    await friendsDrawerChunk.load();
    fireEvent.click(screen.getByTestId(friendsTestid.button));
    await settle({ advance: 0 });
    expect(reads(server).friends).toBe(1);
    socket().deliver({ type: "friends" });
    await settle({ advance: 0 });
    expect(reads(server).friends).toBe(2);
  });

  it("R3576000 a tab hidden for HIDDEN_QUIET_MS lets its socket go and reads nothing, and opens one again when it shows", async () => {
    const server = serve();
    render(<ChallengeToast />);
    await settle({ advance: 0 });
    await goLive();
    const before = reads(server).social;

    setVisibility("hidden");
    await settle({ advance: HIDDEN_QUIET_MS - 1 });
    expect(socket().closedWith, "hidden for less, the socket stays").toBeNull();
    await settle({ advance: 1 });
    expect(socket().closedWith, "quiet: the socket is let go").not.toBeNull();

    await settle({ advance: 5 * SOCIAL_POLL_MS });
    expect(reads(server).social, "quiet: the paused poll reads nothing (R3205000)").toBe(before);
    expect(sockets, "and no socket opens while it stays hidden").toHaveLength(1);

    setVisibility("visible");
    await settle({ advance: 0 });
    expect(sockets, "shown: a socket opens again").toHaveLength(2);
    expect(reads(server).social, "shown: one read").toBe(before + 1);
    await goLive();
    await settle({ advance: 3 * SOCIAL_POLL_MS });
    expect(reads(server).social, "live again: no poll").toBe(before + 1);
  });

  it("R4691001 a shown tab with no input for IDLE_QUIET_MS lets its socket go and reads nothing, and opens one again at its next input", async () => {
    const server = serve();
    render(<ChallengeToast />);
    await settle({ advance: 0 });
    await goLive();
    const before = reads(server).social;

    await settle({ advance: IDLE_QUIET_MS - 1 });
    expect(socket().closedWith, "idle for less, the socket stays").toBeNull();
    await settle({ advance: 1 });
    expect(socket().closedWith, "idle: the socket is let go").not.toBeNull();

    await settle({ advance: 5 * SOCIAL_POLL_MS });
    expect(reads(server).social, "idle: the poll reads nothing").toBe(before);
    expect(sockets, "and no socket opens while nobody uses the tab").toHaveLength(1);

    fireEvent.keyDown(document.body, { key: "a" });
    await settle({ advance: 0 });
    expect(sockets, "used again: a socket opens").toHaveLength(2);
    expect(reads(server).social, "used again: one read").toBe(before + 1);
  });

  it("R4691001 input inside IDLE_QUIET_MS keeps the socket, and the count starts over", async () => {
    serve();
    render(<ChallengeToast />);
    await settle({ advance: 0 });
    await goLive();

    for (let touch = 0; touch < 3; touch += 1) {
      await settle({ advance: IDLE_QUIET_MS - 1 });
      fireEvent.pointerMove(document.body);
    }
    await settle({ advance: 0 });
    expect(sockets).toHaveLength(1);
    expect(socket().closedWith).toBeNull();
  });

  it("R3576000 a tab that shows again before HIDDEN_QUIET_MS keeps its socket, and the count starts over", async () => {
    serve();
    render(<ChallengeToast />);
    await settle({ advance: 0 });
    await goLive();

    for (let glance = 0; glance < 3; glance += 1) {
      setVisibility("hidden");
      await settle({ advance: HIDDEN_QUIET_MS - 1 });
      setVisibility("visible");
      // Answers the woken page's probe (R1441), as the server would.
      socket().deliver({ type: "social", incoming: [], outgoing: [], unread: {} });
      await settle({ advance: 0 });
    }
    expect(sockets).toHaveLength(1);
    expect(socket().closedWith).toBeNull();
  });

  it("R3576000 a quiet tab with a challenge of its own open goes on polling for it (R3205000)", async () => {
    const server = serve(() => ({ incoming: [], outgoing: [OUTGOING] }));
    render(<ChallengeToast />);
    await settle({ advance: 0 });
    await goLive({ incoming: [], outgoing: [OUTGOING] });
    const before = reads(server).social;

    setVisibility("hidden");
    await settle({ advance: HIDDEN_QUIET_MS });
    const atQuiet = reads(server).social;
    expect(socket().closedWith, "quiet: the socket is let go").not.toBeNull();
    expect(atQuiet, "the drop reads at once, since the challenge keeps the poll running").toBeGreaterThan(before);
    await settle({ advance: 2 * SOCIAL_POLL_MS });
    expect(reads(server).social, "and at its pace").toBe(atQuiet + 2);
  });
});
