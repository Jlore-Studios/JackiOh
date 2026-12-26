// #8362: the puzzle leaderboards, with a stubbed server: the board switch and its tabs in the address, the pages, and the
// player's own place pinned whatever page is read (R8362000, R8362001).

import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { resetLocaleForTests } from "../i18n/i18n.ts";
import { announceAccountChange } from "../net/gate.ts";
import type { PuzzleBoard } from "../net/puzzles.ts";
import { clearReadCache } from "../net/readCache.ts";
import { at, meBody, refusal, signIn, stubServer, type Call, type Reply, type StubServer } from "../test/stubServer.ts";
import { puzzlesTestid } from "./testids.ts";

vi.mock("../wasm/index.ts", async (importOriginal) => ({ ...(await importOriginal<Record<string, unknown>>()) }));

const { default: PuzzlesPage } = await import("./PuzzlesPage.tsx");

const BOARDS = "/api/puzzles/leaderboards";

function page(call: Call, over: Partial<PuzzleBoard> = {}): PuzzleBoard {
  return {
    board: call.query.get("board") as PuzzleBoard["board"],
    tab: call.query.get("tab") as PuzzleBoard["tab"],
    rows: [
      { profileId: "p-1", username: "Ann#1", rank: 1, value: 1_640, you: false },
      { profileId: "p-2", username: "Me#2", rank: 2, value: 1_220, you: true },
    ],
    nextAfter: null,
    you: { username: "Me#2", rank: 2, value: 1_220, needed: 0 },
    ...over,
  };
}

function serve(answer: (call: Call) => Reply | undefined = (call) => ({ status: 200, body: page(call) }), account = true): StubServer {
  return stubServer((call) => {
    if (call.path === "/api/auth/me") return account ? { status: 200, body: meBody() } : refusal(401, "unauthorized", "sign in");
    return call.path === BOARDS ? answer(call) : undefined;
  });
}

function open(path: string): void {
  at(path);
  render(<PuzzlesPage />);
}

const address = (): string => window.location.pathname + window.location.search;
const asked = (server: StubServer): string[] => server.to("GET", BOARDS).map((call) => call.query.toString());
const pressed = (group: string): string | null =>
  within(screen.getByTestId(group)).getAllByRole("button", { pressed: true })[0]?.textContent ?? null;
const pick = (group: string, name: string): void => {
  fireEvent.click(within(screen.getByTestId(group)).getByRole("button", { name }));
};

beforeEach(() => {
  window.localStorage.clear();
  clearReadCache();
  resetLocaleForTests();
  signIn();
  announceAccountChange();
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  at("/");
});

describe("the puzzle leaderboards", () => {
  it("opens on the puzzle rating, with the player's own row marked and their place above", async () => {
    const server = serve();
    open("/puzzles/leaderboards");
    const rows = await screen.findAllByTestId(puzzlesTestid.boardRow);
    expect(rows.map((row) => row.textContent)).toEqual(["1Ann#11,640", "2Me#2(you)1,220"]);
    expect(rows.map((row) => row.dataset.you)).toEqual([undefined, "you"]);
    expect(screen.getByTestId(puzzlesTestid.boardOwn)).toHaveTextContent("You're #2, with 1,220");
    expect(asked(server)).toEqual(["board=rating&tab=all"]);
    expect(screen.queryByTestId(puzzlesTestid.boardTabs)).toBeNull();
    expect(screen.queryByTestId(puzzlesTestid.boardNext)).toBeNull();
  });

  it("#9174 draws the rows as a ladder, with the server's places and the own row marked", async () => {
    // Tied players share the server's place (R8362000), so the place is never the row's position.
    const tied = [
      { profileId: "p-1", username: "Ann#1", rank: 1, value: 1_640, you: false },
      { profileId: "p-2", username: "Bea#4", rank: 7, value: 1_220, you: false },
      { profileId: "p-3", username: "Me#2", rank: 7, value: 1_220, you: true },
    ];
    serve((call) => ({ status: 200, body: page(call, { rows: tied }) }));
    open("/puzzles/leaderboards");
    const list = await screen.findByTestId(puzzlesTestid.boardRows);
    expect(list.tagName).toBe("OL");
    expect(list).toHaveClass("ladder", "ladder--puzzles");
    const rows = within(list).getAllByTestId(puzzlesTestid.boardRow);
    expect(rows.map((row) => row.querySelector(".ladder-row__place")?.textContent)).toEqual(["1", "7", "7"]);
    expect(rows.map((row) => row.querySelector(".ladder-row__you")?.textContent)).toEqual([undefined, undefined, "(you)"]);
    expect(screen.queryByRole("table")).toBeNull();
  });

  it("R1581000 the board and difficulty switches stand above the scrolling region", async () => {
    serve();
    open("/puzzles/leaderboards?board=solved&tab=hard");
    const rows = await screen.findByTestId(puzzlesTestid.boardRows);
    const region = screen.getByTestId(puzzlesTestid.boards).querySelector<HTMLElement>(".one-screen__body");
    if (region === null) throw new Error("the leaderboard has no scrolling region");
    expect(region).toContainElement(rows);
    // Nothing in a short list may take the focus, so the region does, to be scrolled from the keyboard.
    expect(region).toHaveAttribute("tabindex", "0");
    for (const id of [puzzlesTestid.boardSwitch, puzzlesTestid.boardTabs]) {
      const switches = screen.getByTestId(id);
      expect(region).not.toContainElement(switches);
      expect(switches.compareDocumentPosition(region) & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(0);
    }
  });

  it("carries the board and its tab in the address, both ways", async () => {
    const server = serve();
    open("/puzzles/leaderboards?board=solved&tab=hard");
    await screen.findByTestId(puzzlesTestid.boardRows);
    expect([pressed(puzzlesTestid.boardSwitch), pressed(puzzlesTestid.boardTabs)]).toEqual(["Puzzles solved", "Hard"]);
    pick(puzzlesTestid.boardTabs, "Easy");
    await waitFor(() => expect(asked(server)).toHaveLength(2));
    expect(address()).toBe("/puzzles/leaderboards?board=solved&tab=easy");
    // Another board starts on its All, which Puzzle Rush calls Mixed.
    pick(puzzlesTestid.boardSwitch, "Puzzle Rush");
    await waitFor(() => expect(asked(server)).toHaveLength(3));
    expect(address()).toBe("/puzzles/leaderboards?board=rush");
    expect(pressed(puzzlesTestid.boardTabs)).toBe("Mixed");
    pick(puzzlesTestid.boardSwitch, "Battle rating");
    await waitFor(() => expect(asked(server)).toHaveLength(4));
    expect(screen.queryByTestId(puzzlesTestid.boardTabs)).toBeNull();
    expect(asked(server)).toEqual(["board=solved&tab=hard", "board=solved&tab=easy", "board=rush&tab=all", "board=battle&tab=all"]);
  });

  it("reads an address it does not know as the first board, and a rating's tab as All", async () => {
    const server = serve();
    open("/puzzles/leaderboards?board=streak&tab=hard");
    await screen.findByTestId(puzzlesTestid.boardRows);
    expect(asked(server)).toEqual(["board=rating&tab=all"]);
  });

  it("R8362001 goes on by the server's cursor and back to the top, the own place staying", async () => {
    const edge = "1220_0b9d3a4e-5c1f-4a77-8e2d-6f1a9c3b7d10";
    const third = { profileId: "p-3", username: "Cat#3", rank: 51, value: 900, you: false };
    const server = serve((call) => ({
      status: 200,
      body: call.query.get("after") === edge ? page(call, { rows: [third] }) : page(call, { nextAfter: edge }),
    }));
    open("/puzzles/leaderboards?board=daily");
    expect(await screen.findByTestId(puzzlesTestid.boardFirst)).toBeDisabled();
    fireEvent.click(screen.getByTestId(puzzlesTestid.boardNext));
    await waitFor(() => expect(screen.getByTestId(puzzlesTestid.boardRows)).toHaveTextContent("51Cat#3900"));
    expect(screen.getByTestId(puzzlesTestid.boardOwn)).toHaveTextContent("You're #2");
    expect(screen.getByTestId(puzzlesTestid.boardNext)).toBeDisabled();
    fireEvent.click(screen.getByTestId(puzzlesTestid.boardFirst));
    await waitFor(() => expect(screen.getByTestId(puzzlesTestid.boardRows)).toHaveTextContent("1Ann#1"));
    // R2125000: the page kept from a moment ago is not asked for again.
    expect(server.to("GET", BOARDS)).toHaveLength(2);
  });

  it("R8362000 says what an unlisted player still needs", async () => {
    const needs = { rating: 1, battle: 3, solved: 0 } as Record<string, number>;
    serve((call) => ({
      status: 200,
      body: page(call, { rows: [], you: { username: "Me#2", rank: null, value: 0, needed: needs[call.query.get("board") ?? ""] ?? 0 } }),
    }));
    open("/puzzles/leaderboards");
    expect(await screen.findByTestId(puzzlesTestid.boardOwn)).toHaveTextContent("Play 1 more rated puzzle to be listed.");
    expect(screen.getByTestId(puzzlesTestid.boardEmpty)).toHaveTextContent("Nobody here yet.");
    pick(puzzlesTestid.boardSwitch, "Battle rating");
    await waitFor(() => expect(screen.getByTestId(puzzlesTestid.boardOwn)).toHaveTextContent("Play 3 more rated battles to be listed."));
    pick(puzzlesTestid.boardSwitch, "Puzzles solved");
    await waitFor(() => expect(screen.getByTestId(puzzlesTestid.boardOwn)).toHaveTextContent("You aren't on this list yet."));
  });

  it("offers another try when the read fails, and a guest their sign-in", async () => {
    let failing = true;
    serve((call) => (failing ? refusal(500, "internal", "down") : { status: 200, body: page(call, { you: null }) }), false);
    window.localStorage.clear();
    announceAccountChange();
    open("/puzzles/leaderboards");
    const retry = await screen.findByTestId(puzzlesTestid.retry);
    failing = false;
    fireEvent.click(retry);
    const link = await screen.findByRole("link", { name: "Sign in" });
    expect(link.closest("p")).toHaveTextContent("Sign in to see your own place.");
    expect(screen.queryByTestId(puzzlesTestid.boardOwn)).toBeNull();
    // #9339: the link leaves for sign-in without a page load.
    expect(link).toHaveAttribute("href", "/login");
    expect(fireEvent.click(link, { button: 0 })).toBe(false);
    expect(window.location.pathname).toBe("/login");
  });
});
