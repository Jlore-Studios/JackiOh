// What the rest of the app shows of Jlore Jlards, and only where the server has it open (R10378000): the leaderboard's
// tab, the lobby's and a challenge's modes, the account's rank and the match history.

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { LobbyScreen } from "../lobby/LobbyScreen.tsx";
import { lobbyTestid } from "../lobby/testids.ts";
import type { OnlineReplayListing } from "../net/api.ts";
import { noteJlardsOpen } from "../net/jlardsOpen.ts";
import { forgetQueued, readWaiting, rememberQueued } from "../net/liveGame.ts";
import AccountRoute, { accountTestid } from "../routes/account.tsx";
import LeaderboardRoute from "../routes/leaderboard.tsx";
import { resultText } from "../routes/replayWords.ts";
import { at, signIn, stubServer, type StubServer } from "../test/stubServer.ts";
import { CHALLENGE_CHOICE_KEY } from "../together/challengeChoice.ts";
import { ChallengeDialog } from "../together/ChallengeDialog.tsx";
import { challengeModeTestid, togetherTestid } from "../together/testids.ts";
import { jlardsTestid } from "./testids.ts";

const TOKEN = "tok-around";
const CODE = "K7Q2XM";
const SLOW = { timeout: 5000 };
const SEASON = "v0.5";
const RAISIN = { tier: "raisin", placementsPlayed: 1, placementGames: 5 };

function rankOf(ladder: string): object {
  return { season: SEASON, ladder, profileId: "p-1", username: "Ana", rank: RAISIN, streak: 0, record: { games: 4, wins: 3, losses: 1, draws: 0 }, badges: [] };
}

function lobbyOf(mode: string): object {
  const seat = { state: "choosing", deck: null, random: false };
  return {
    kind: "lobby",
    code: CODE,
    settings: { format: "duel", mode },
    expiresAt: Date.now() + 900_000,
    you: "host",
    yourPick: null,
    seats: [
      { ...seat, role: "host", player: { profileId: "p-1", username: "Ana" } },
      { ...seat, role: "guest", player: null },
    ],
    startedAt: null,
    matchId: null,
    seriesId: null,
  };
}

const LISTED: OnlineReplayListing = {
  matchId: "0b9d3a4e-5c1f-4a77-8e2d-6f1a9c3b7d10",
  mode: "jlards",
  endedAt: 0,
  seat: "p1",
  result: "win",
  onValor: true,
  turns: 20,
  steps: 80,
  portraits: { p1: "gary", p2: "timmy" },
  opponent: { profileId: "p-2", username: "Bo" },
};

function serve(mode = "bo1"): StubServer {
  return stubServer(({ method, path, query }) => {
    if (method === "POST" && path === "/api/challenges") return { status: 200, body: { challengeId: "ch-1", roomCode: CODE } };
    if (method === "POST") return { status: 204 };
    const ladder = query.get("ladder") ?? "constructed";
    const bodies: Record<string, object> = {
      [`/api/lobbies/${CODE}`]: lobbyOf(mode),
      "/api/decks": { catalogVersion: "v1", decks: [], trios: [], limits: { decks: 20, trios: 10, nameLength: 40 } },
      "/api/social": { incoming: [], outgoing: [], unread: {} },
      "/api/friends": { friends: [], incoming: [], outgoing: [], blocked: [] },
      "/api/ranked": rankOf(ladder),
      "/api/leaderboard": { season: SEASON, ladder, jlorious: [], tiers: [], raisins: 1, you: RAISIN },
      "/api/replays": { replays: [LISTED], nextBefore: null },
      "/api/profile": {
        id: "p-1",
        email: "ana@example.com",
        status: "active",
        record: { wins: 3, losses: 1, draws: 0 },
        gamesPlayed: 4,
        winRate: 0.75,
        rankedEligible: true,
        createdAt: "2026-01-01T00:00:00Z",
      },
    };
    const body = bodies[path];
    return body === undefined ? undefined : { status: 200, body };
  });
}

beforeEach(() => {
  noteJlardsOpen(null);
  signIn(TOKEN);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  forgetQueued();
  noteJlardsOpen(null);
  window.localStorage.clear();
  window.sessionStorage.clear();
  at("/");
});

const nowOpen = (): void => {
  act(() => {
    noteJlardsOpen(true);
  });
};

describe("R10378000 the leaderboard", () => {
  it("R10378000 has the mode's tab only while it is on, which reads its own ladder and names it in the address", async () => {
    const server = serve();
    at("/leaderboard");
    render(<LeaderboardRoute token={TOKEN} />);
    await screen.findByRole("button", { name: "All random" }, SLOW);
    expect(screen.queryByRole("button", { name: "Jlore Jlards" })).toBeNull();
    nowOpen();
    fireEvent.click(screen.getByRole("button", { name: "Jlore Jlards" }));
    expect(window.location.search).toBe("?ladder=jlards");
    await waitFor(() => {
      expect(server.to("GET", "/api/leaderboard").at(-1)?.query.get("ladder")).toBe("jlards");
    }, SLOW);
  });

  it("R10378000 an address that names its ladder opens on it, and on Constructed while the mode is off", async () => {
    serve();
    at("/leaderboard?ladder=jlards");
    render(<LeaderboardRoute token={TOKEN} />);
    expect(await screen.findByRole("button", { name: "Constructed" }, SLOW)).toHaveAttribute("aria-pressed", "true");
    cleanup();
    nowOpen();
    render(<LeaderboardRoute token={TOKEN} />);
    expect(await screen.findByRole("button", { name: "Jlore Jlards" }, SLOW)).toHaveAttribute("aria-pressed", "true");
  });
});

describe("R10378000 playing a friend", () => {
  const modesOf = (select: HTMLElement): string[] => within(select).getAllByRole("option").map((option) => option.textContent);

  it("R10378000 the lobby offers the mode only while it is on, and one set to it still says so", async () => {
    serve();
    at(`/lobby/${CODE}`);
    render(<LobbyScreen token={TOKEN} code={CODE} />);
    const settings = await screen.findByTestId(lobbyTestid.settings, undefined, SLOW);
    expect(modesOf(settings)).toEqual(["1v1 · Best of 1", "1v1 · Conquest", "1v1 · All random"]);
    nowOpen();
    expect(modesOf(settings)).toEqual(["1v1 · Best of 1", "1v1 · Conquest", "1v1 · All random", "1v1 · Jlore Jlards"]);
    cleanup();

    noteJlardsOpen(null);
    serve("jlards");
    render(<LobbyScreen token={TOKEN} code={CODE} />);
    expect(await screen.findByTestId(lobbyTestid.settings, undefined, SLOW)).toHaveDisplayValue("1v1 · Jlore Jlards");
    expect(screen.getByText(/No deck needed: you both start with the same small deck/u)).toBeInTheDocument();
  });

  it("R10378000 a challenge offers it only while it is on, with no deck to pick, and a remembered one waits for that", async () => {
    window.localStorage.setItem(CHALLENGE_CHOICE_KEY, JSON.stringify({ mode: "jlards", deckId: null, trioId: null }));
    const server = serve();
    render(<ChallengeDialog friend={{ profileId: "p-2", username: "Bo" }} onClose={vi.fn()} onSent={vi.fn()} />);
    expect(screen.queryByTestId(challengeModeTestid("jlards"))).toBeNull();
    expect(screen.getByTestId(challengeModeTestid("bo1"))).toBeChecked();
    nowOpen();
    expect(screen.getByTestId(challengeModeTestid("jlards"))).toBeChecked();
    // R10807001: at the level picked.
    fireEvent.click(screen.getByTestId(jlardsTestid.complexityLevel(1)));
    fireEvent.click(screen.getByTestId(togetherTestid.challengeSend));
    await waitFor(() => {
      expect(server.to("POST", "/api/challenges")[0]?.body).toMatchObject({ mode: "jlards", complexity: 1 });
    }, SLOW);
  });
});

describe("R10378000 the account", () => {
  it("R10378000 shows the mode's rank and record only while it is on, and asks for them only then", async () => {
    const server = serve();
    at("/account");
    render(<AccountRoute token={TOKEN} />);
    await screen.findByTestId(accountTestid.randomRank, undefined, SLOW);
    expect(screen.queryByTestId(accountTestid.jlardsRank)).toBeNull();
    expect(server.to("GET", "/api/ranked").some((call) => call.query.get("ladder") === "jlards")).toBe(false);
    nowOpen();
    expect(await screen.findByTestId(accountTestid.jlardsRank, undefined, SLOW)).toHaveTextContent("Season v0.5");
    expect(screen.getByTestId(accountTestid.jlardsSeasonRecord)).toHaveTextContent("3–1–0");
  });

  it("R10378001 the match history names the mode and says when Valor decided the game", async () => {
    serve();
    at("/account?section=history");
    render(<AccountRoute token={TOKEN} />);
    const row = await screen.findByTestId(accountTestid.historyRow(LISTED.matchId), undefined, SLOW);
    expect(row).toHaveTextContent("Won on Valor");
    expect(row).toHaveTextContent("Jlore Jlards");
    const { onValor: _, ...plain } = LISTED;
    expect(resultText(plain)).toBe("Win");
    expect(resultText({ ...LISTED, result: "loss" })).toBe("Lost on Valor");
  });
});

it("R9262002 a tab whose storage is blocked still waits in the mode's queue", () => {
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new Error("blocked");
  });
  rememberQueued("jlards");
  expect(readWaiting()).toBe("jlards");
});
