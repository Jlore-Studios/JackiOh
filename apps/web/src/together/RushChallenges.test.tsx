// R8361002: a friend's challenge to a Rush battle: the toast, the inbox row, the dialog's and the menu's option, and
// the challenger taken to the battle once the friend accepts.

import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { resetLocaleForTests } from "../i18n/i18n.ts";
import { inboxItems } from "../inbox/order.ts";
import type { PlayerRef, RushChallenge, SocialRush } from "../net/social.ts";
import { setPuzzlesOpenForTests } from "../puzzles/config.ts";
import { at, meBody, refusal, signIn, stubServer, type Call, type Reply, type StubServer } from "../test/stubServer.ts";
import { ChallengeDialog } from "./ChallengeDialog.tsx";
import { ChallengeToast } from "./ChallengeToast.tsx";
import { followChallenge, followingChallenge, stopFollowingChallenge } from "./follow.ts";
import { menuItemsOf } from "./friendGroups.ts";
import { friendsBadgeCount, reloadSocial, useSocialReads } from "./socialPoll.ts";
import { challengeKindTestid, rushToastTestid, togetherTestid } from "./testids.ts";

const ME: PlayerRef = { profileId: "profile-1", username: "Me#1" };
const ANN: PlayerRef = { profileId: "f-ann", username: "Ann#2" };
const NOBODY: SocialRush = { incoming: [], outgoing: [], battle: null };
const FROM_ANN: RushChallenge = { challengeId: "rc-1", from: ANN, to: ME, expiresAt: "2099-01-01T00:00:00.000Z" };
const TO_ANN: RushChallenge = { ...FROM_ANN, challengeId: "rc-2", from: ME, to: ANN };

function serve(rush: () => SocialRush, special?: (call: Call) => Reply | undefined): StubServer {
  return stubServer((call) => {
    const mine = special?.(call);
    if (mine !== undefined) return mine;
    if (call.path === "/api/auth/me") return { status: 200, body: meBody() };
    if (call.path === "/api/social") return { status: 200, body: { incoming: [], outgoing: [], unread: {}, rush: rush() } };
    return undefined;
  });
}

function Badge(): string {
  return String(friendsBadgeCount(useSocialReads()));
}

const here = (): string => window.location.pathname + window.location.search;

/** What the tab last read: the battle it names, and how many reads were answered. */
function Read(): ReactElement {
  const { rush, challengeReads } = useSocialReads();
  return <p data-testid="read">{`${rush.battle ?? "none"} ${String(challengeReads)}`}</p>;
}

/** The shell's toast over a tab at `path`, once it has applied the first read. */
async function shellAt(path: string): Promise<void> {
  at(path);
  render(
    <>
      <ChallengeToast />
      <Read />
    </>,
  );
  await waitFor(() => {
    expect(screen.getByTestId("read")).toHaveTextContent(/ 1$/u);
  });
}

/** The next read, applied. */
async function readAgain(battle: string): Promise<void> {
  const before = Number(screen.getByTestId("read").textContent.split(" ")[1]);
  reloadSocial();
  await waitFor(() => {
    expect(screen.getByTestId("read")).toHaveTextContent(`${battle} ${String(before + 1)}`);
  });
}

beforeEach(() => {
  window.localStorage.clear();
  resetLocaleForTests();
  stopFollowingChallenge();
  at("/decks");
  signIn();
});

afterEach(() => {
  cleanup();
  setPuzzlesOpenForTests(false);
  stopFollowingChallenge();
  vi.unstubAllGlobals();
  at("/");
});

describe("R8361002 a challenge to a Rush battle", () => {
  it("R8361002 is a toast whose Accept goes to the battle, counted on the Friends badge", async () => {
    let rush: SocialRush = { ...NOBODY, incoming: [FROM_ANN] };
    const server = serve(
      () => rush,
      (call) => {
        if (call.path !== "/api/puzzles/battles/challenges/rc-1/accept") return undefined;
        rush = { ...NOBODY, battle: "b-1" };
        return { status: 200, body: { battleId: "b-1" } };
      },
    );
    render(
      <>
        <ChallengeToast />
        <p data-testid="badge">
          <Badge />
        </p>
      </>,
    );
    expect(await screen.findByTestId(rushToastTestid.toast)).toHaveTextContent("Ann#2 challenges you to a Rush battle.");
    expect(screen.getByTestId("badge")).toHaveTextContent("1");
    fireEvent.click(screen.getByTestId(rushToastTestid.accept));
    await waitFor(() => {
      expect(here()).toBe("/puzzles/battle?id=b-1");
    });
    expect(server.to("POST", "/api/puzzles/battles/challenges/rc-1/accept")).toHaveLength(1);
    await waitFor(() => {
      expect(screen.queryByTestId(rushToastTestid.toast)).toBeNull();
    });
    expect(screen.queryByTestId(rushToastTestid.battle), "already there").toBeNull();
  });

  it("R8361002 shows a refusal in the server's words, and Decline sends it back", async () => {
    let rush: SocialRush = { ...NOBODY, incoming: [FROM_ANN] };
    serve(
      () => rush,
      (call) => {
        if (call.path.endsWith("/accept")) return refusal(409, "busy", "They're playing a game right now.");
        if (!call.path.endsWith("/decline")) return undefined;
        rush = NOBODY;
        return { status: 204 };
      },
    );
    render(<ChallengeToast />);
    fireEvent.click(await screen.findByTestId(rushToastTestid.accept));
    expect(await screen.findByTestId(rushToastTestid.error)).toHaveTextContent("They're playing a game right now.");
    expect(here()).toBe("/decks");
    fireEvent.click(screen.getByTestId(rushToastTestid.decline));
    await waitFor(() => {
      expect(screen.queryByTestId(rushToastTestid.toast)).toBeNull();
    });
  });

  it("R8361002 takes the challenger to the battle once the friend accepts", async () => {
    let rush: SocialRush = { ...NOBODY, outgoing: [TO_ANN] };
    const server = serve(() => rush);
    render(<ChallengeToast />);
    await waitFor(() => {
      expect(server.to("GET", "/api/social").length).toBeGreaterThan(0);
    });
    expect(here()).toBe("/decks");
    // The poll goes on for an open challenge of the player's own; this read stands for its next one.
    await waitFor(() => {
      rush = { ...NOBODY, battle: "b-2" };
      reloadSocial();
      expect(here()).toBe("/puzzles/battle?id=b-2");
    });
  });

  it("R8361002 takes the challenger from an older battle's page to the new one", async () => {
    let rush: SocialRush = { ...NOBODY, outgoing: [TO_ANN] };
    serve(() => rush);
    await shellAt("/puzzles/battle?id=b-old");
    rush = { ...NOBODY, battle: "b-new" };
    await readAgain("b-new");
    expect(here()).toBe("/puzzles/battle?id=b-new");
  });

  it("R8361002 takes the challenger there from the battle page with no battle chosen", async () => {
    let rush: SocialRush = { ...NOBODY, outgoing: [TO_ANN] };
    serve(() => rush);
    await shellAt("/puzzles/battle");
    rush = { ...NOBODY, battle: "b-new" };
    await readAgain("b-new");
    expect(here()).toBe("/puzzles/battle?id=b-new");
  });

  it("R8361002 offers the way to a new battle from an older battle's page", async () => {
    serve(() => ({ ...NOBODY, battle: "b-new" }));
    await shellAt("/puzzles/battle?id=b-old");
    expect(here()).toBe("/puzzles/battle?id=b-old");
    fireEvent.click(screen.getByTestId(rushToastTestid.go));
    expect(here()).toBe("/puzzles/battle?id=b-new");
    expect(screen.queryByTestId(rushToastTestid.battle), "already there").toBeNull();
  });

  it("R8361002 a live challenge sent beside a battle left behind moves nobody to the battle", async () => {
    serve(() => ({ ...NOBODY, battle: "b-3" }));
    await shellAt("/decks");
    expect(screen.getByTestId(rushToastTestid.battle)).toBeInTheDocument();
    // What the challenge dialog does as it sends a friend a live challenge.
    followChallenge();
    await readAgain("b-3");
    expect(here()).toBe("/decks");
    expect(screen.getByTestId(rushToastTestid.battle)).toBeInTheDocument();
    expect(followingChallenge(), "the live challenge is still followed").toBe(true);
  });

  it("R8361002 shows nothing on the battle's own page and moves nobody twice", async () => {
    // Another challenge stays open, so each read is still followed.
    let rush: SocialRush = { ...NOBODY, outgoing: [TO_ANN] };
    serve(() => rush);
    followChallenge();
    await shellAt("/puzzles/battle?id=b-new");
    const entries = window.history.length;
    rush = { ...rush, battle: "b-new" };
    await readAgain("b-new");
    await readAgain("b-new");
    expect(screen.queryByTestId(rushToastTestid.battle)).toBeNull();
    expect(window.history.length).toBe(entries);
    expect(here()).toBe("/puzzles/battle?id=b-new");
  });

  it("R8361002 shows no notice on the battle page with no battle chosen", async () => {
    // The rated queue is on that page, and takes a matched player in itself.
    serve(() => ({ ...NOBODY, battle: "b-new" }));
    await shellAt("/puzzles/battle");
    expect(screen.getByTestId("read")).toHaveTextContent("b-new");
    expect(screen.queryByTestId(rushToastTestid.battle)).toBeNull();
    expect(here()).toBe("/puzzles/battle");
  });

  it("R8361002 offers the way back to a battle left behind, and moves nobody by itself", async () => {
    serve(() => ({ ...NOBODY, battle: "b-3" }));
    render(<ChallengeToast />);
    const go = await screen.findByTestId(rushToastTestid.go);
    expect(here()).toBe("/decks");
    fireEvent.click(go);
    expect(here()).toBe("/puzzles/battle?id=b-3");
  });

  it("R8361002 is an option of the challenge dialog once the puzzles are open, with nothing to pick", async () => {
    const server = serve(
      () => NOBODY,
      (call) => (call.path === "/api/puzzles/battles/challenges" ? { status: 201, body: { challengeId: "rc-2", expiresAt: TO_ANN.expiresAt } } : undefined),
    );
    const onSent = vi.fn();
    const dialog = <ChallengeDialog friend={ANN} onClose={vi.fn()} onSent={onSent} />;
    const { unmount } = render(dialog);
    expect(screen.queryByTestId(challengeKindTestid("rush"))).toBeNull();
    unmount();
    setPuzzlesOpenForTests(true);
    render(dialog);
    fireEvent.click(screen.getByTestId(challengeKindTestid("rush")));
    fireEvent.click(screen.getByTestId(togetherTestid.challengeSend));
    await waitFor(() => {
      expect(onSent).toHaveBeenCalledTimes(1);
    });
    expect(server.to("POST", "/api/puzzles/battles/challenges")[0]?.body).toEqual({ friendId: "f-ann" });
    expect(server.to("POST", "/api/challenges")).toHaveLength(0);
    expect(followingChallenge()).toBe(true);
  });

  it("R8361002 is in an online friend's menu alone, and in the inbox until it lapses", () => {
    const friend = { ...ANN, status: "online", watchable: false, matchId: null } as Parameters<typeof menuItemsOf>[0];
    const offered = { lobby: false, remove: false, block: false, rush: true };
    expect(menuItemsOf(friend, "challenge", offered)).toEqual(["chat", "daily", "rush"]);
    expect(menuItemsOf({ ...friend, status: "offline" }, "daily", offered)).toEqual(["chat"]);
    expect(menuItemsOf(friend, "challenge", { ...offered, rush: false })).toEqual(["chat", "daily"]);
    const input = { challenges: [], rush: [FROM_ANN], invites: [], daily: null, requests: [], shared: [] };
    expect(inboxItems(input, Date.now()).map((item) => [item.kind, item.key])).toEqual([["rushChallenge", "rush:rc-1"]]);
    expect(inboxItems(input, Date.parse(FROM_ANN.expiresAt))).toEqual([]);
  });
});
