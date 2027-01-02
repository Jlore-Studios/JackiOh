// `/battlegrounds/leaderboard` (#9263), with a stubbed server: the pages, and the player's own row on them or not (R9263000).

import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { resetLocaleForTests } from "../i18n/i18n.ts";
import type { BgBoard } from "../net/battlegrounds.ts";
import { noteBattlegroundsOpen } from "../net/battlegroundsOpen.ts";
import { paths } from "../net/navigate.ts";
import { clearReadCache } from "../net/readCache.ts";
import { expectEmptyState } from "../test/empty.ts";
import { at, meBody, signIn, stubServer, type Call, type Reply, type StubServer } from "../test/stubServer.ts";
import { bgTestid } from "./testids.ts";

const { App } = await import("../main.tsx");
await import("./Leaderboard.tsx");

const BOARD = "/api/battlegrounds/leaderboard";
const SLOW = { timeout: 5000 };

const row = (rank: number, username: string, over: Partial<BgBoard["rows"][number]> = {}): BgBoard["rows"][number] => ({
  rank,
  profileId: `p-${username}`,
  username,
  rating: 1_300 - rank,
  games: 40,
  top4Rate: 0.584,
  you: false,
  ...over,
});

const ME = { rank: 2, username: "Me#2", rating: 1_298, games: 1, top4Rate: 1, needed: 0 };

function board(over: Partial<BgBoard> = {}): BgBoard {
  return { rows: [row(1, "Ann#1"), row(2, "Me#2", { games: 1, top4Rate: 1, you: true })], nextAfter: null, you: ME, ...over };
}

function serve(answer: (call: Call) => Reply): StubServer {
  return stubServer((call) => {
    if (call.path === "/api/auth/me") return { status: 200, body: meBody({ battlegroundsOpen: true }) };
    if (call.path === "/api/battlegrounds/constants") return { status: 200, body: { open: true } };
    return call.path === BOARD ? answer(call) : undefined;
  });
}

const found = (testId: string): Promise<HTMLElement> => screen.findByTestId(testId, undefined, SLOW);
const texts = (list: HTMLElement): (string | null)[] => within(list).getAllByTestId(bgTestid.boardRow).map((each) => each.textContent);

function open(answer: (call: Call) => Reply): StubServer {
  const server = serve(answer);
  signIn();
  at(paths.battlegroundsLeaderboard);
  render(<App />);
  return server;
}

function reset(): void {
  window.localStorage.clear();
  window.sessionStorage.clear();
  clearReadCache();
  resetLocaleForTests();
  noteBattlegroundsOpen(null);
}

beforeEach(reset);
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  reset();
  at("/");
});

describe("the Battlegrounds leaderboard", () => {
  it("lists places, names, games, top 4 rates and ratings, under a heading and a title of its own", async () => {
    open(() => ({ status: 200, body: board() }));
    const rows = await found(bgTestid.boardRows);
    expect(texts(rows)).toEqual(["1Ann#140 games · Top 4: 58%Rating 1,299", "2Me#2(you)1 game · Top 4: 100%Rating 1,298"]);
    expect(rows.tagName).toBe("OL");
    expect(rows).toHaveClass("ladder", "ladder--battlegrounds");
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Battlegrounds leaderboard");
    expect(document.title).toBe("Battlegrounds leaderboard · JackiOh");
    expect(screen.queryByTestId(bgTestid.boardNext)).toBeNull();
  });

  it("R9263000 the own row is pinned above the rows whatever page is read, and marked in them on its own page", async () => {
    const server = open((call) => {
      const next = call.query.get("after") === "c-1";
      return { status: 200, body: next ? board({ rows: [row(51, "Bea#4"), row(51, "Cai#5")] }) : board({ nextAfter: "c-1" }) };
    });
    const first = await found(bgTestid.boardRows);
    const own = screen.getByTestId(bgTestid.boardOwn);
    expect(texts(own)).toEqual(["2Me#2(you)1 game · Top 4: 100%Rating 1,298"]);
    expect(own.compareDocumentPosition(first) & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(0);
    expect(within(first).getAllByTestId(bgTestid.boardRow).map((each) => each.dataset.you)).toEqual([undefined, "you"]);
    expect(screen.getByTestId(bgTestid.boardFirst)).toBeDisabled();

    fireEvent.click(screen.getByTestId(bgTestid.boardNext));
    await screen.findByText("Bea", undefined, SLOW);
    // Tied players share the server's place, so the place is never the row's position.
    expect(within(screen.getByTestId(bgTestid.boardRows)).getAllByTestId(bgTestid.boardRow).map((each) => each.querySelector(".ladder-row__place")?.textContent)).toEqual(["51", "51"]);
    expect(texts(screen.getByTestId(bgTestid.boardOwn))).toHaveLength(1);
    expect(screen.getByTestId(bgTestid.boardNext)).toBeDisabled();
    expect(server.to("GET", BOARD).map((call) => call.query.get("after"))).toEqual([null, "c-1"]);

    fireEvent.click(screen.getByTestId(bgTestid.boardFirst));
    await screen.findByText("Ann", undefined, SLOW);
  });

  it("the keyboard stays with the list once a page's button is gone", async () => {
    open((call) => ({ status: 200, body: board({ nextAfter: call.query.has("after") ? null : "c-1" }) }));
    fireEvent.click(await found(bgTestid.boardNext));
    expect(document.activeElement).toBe(screen.getByRole("region", { name: "Battlegrounds leaderboard" }));
  });

  it("R9263000 a player it doesn't list yet reads the games to go, and the ones to come", async () => {
    open(() => ({ status: 200, body: board({ rows: [], you: { ...ME, rank: null, games: 3, top4Rate: null, needed: 2 } }) }));
    expect(await found(bgTestid.boardOwn)).toHaveTextContent("Games this season: 3. 2 more to be on the leaderboard.");
    expect(texts(screen.getByTestId(bgTestid.boardOwn))).toEqual(["–Me#2(you)3 gamesRating 1,298"]);
    expect(screen.getByText("Nobody here yet.")).toBeTruthy();
    expect(screen.queryByTestId(bgTestid.boardRows)).toBeNull();
  });

  it("R2108000 an empty board draws the shared empty state, with no next step", async () => {
    open(() => ({ status: 200, body: board({ rows: [] }) }));
    const words = await found(bgTestid.boardEmpty);
    expect(words.textContent).toBe("Nobody here yet.");
    expect(expectEmptyState(words).querySelector("a, button")).toBeNull();
    expect(screen.getByTestId(bgTestid.boardOwn)).toBeTruthy();
  });

  it("a read that fails says so and tries again", async () => {
    let down = true;
    open(() => (down ? { status: 503 } : { status: 200, body: board() }));
    await found(bgTestid.boardFailed);
    down = false;
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    await found(bgTestid.boardRows);
  });

  it("signed out, it asks for an account and reads no one's rating", async () => {
    const server = serve(() => ({ status: 200, body: board() }));
    at(paths.battlegroundsLeaderboard);
    render(<App />);
    await waitFor(() => expect(window.location.pathname).toBe(paths.login), SLOW);
    expect(server.to("GET", BOARD)).toEqual([]);
  });
});
