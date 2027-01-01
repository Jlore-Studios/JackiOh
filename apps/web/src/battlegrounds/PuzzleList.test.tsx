// `/battlegrounds/puzzles` (§18.15), with a stubbed server: three tiers from the server, a refusal with a retry,
// and payloads that carry no answer.

import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { resetLocaleForTests } from "../i18n/i18n.ts";
import type { BattlegroundsPuzzleTier } from "../net/battlegrounds.ts";
import { noteBattlegroundsOpen } from "../net/battlegroundsOpen.ts";
import { paths } from "../net/navigate.ts";
import { clearReadCache } from "../net/readCache.ts";
import { at, meBody, signIn, stubServer, type Call, type Reply, type StubServer } from "../test/stubServer.ts";
import type { BgPuzzle } from "../wire/generated/BgPuzzle.ts";
import { bgTestid } from "./testids.ts";

const { App } = await import("../main.tsx");
await import("./BattlegroundsRoutes.tsx");

const SLOW = { timeout: 5000 };

const TIERS: BattlegroundsPuzzleTier[] = ["easy", "medium", "hard"];

function puzzle(over: Partial<BgPuzzle> = {}): BgPuzzle {
  return {
    version: { catalog: "catalog", content: "content" },
    position: {
      round: 6,
      gold: 9,
      solver: { tier: 2, health: 20, hero: "bg-hero-mr-vanilla", board: [], backrow: [] },
      enemy: { tier: 2, health: 20, hero: "bg-hero-mr-vanilla", board: [], backrow: [] },
      shop: { units: [] },
    },
    goal: { kind: "win" },
    seeds: ["1-puzzle-x", "2-puzzle-x"],
    ...over,
  } as BgPuzzle;
}

/** `next`'s answer (R9973002): the puzzle under its id, tier and rating, and the caller's rating. */
function next(): { puzzle: { id: string; tier: string; rating: number; puzzle: BgPuzzle }; rating: number } {
  return { puzzle: { id: "p", tier: "easy", rating: 1000, puzzle: puzzle() }, rating: 1500 };
}

function serve(answer: (tier: string | null) => Reply): StubServer {
  return stubServer((call: Call) => {
    if (call.path === "/api/auth/me") return { status: 200, body: meBody({ battlegroundsOpen: true }) };
    if (call.path === "/api/battlegrounds/constants") return { status: 200, body: { open: true } };
    if (call.path === "/api/battlegrounds/puzzles/next") return answer(call.query.get("tier"));
    return undefined;
  });
}

function open(server: StubServer, search = ""): void {
  void server;
  signIn();
  at(`${paths.battlegroundsPuzzles}${search}`);
  render(<App />);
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

describe("the Battlegrounds puzzle list", () => {
  it("shows Easy, Medium and Hard puzzles from the server", async () => {
    const seen: string[] = [];
    const server = serve((tier) => {
      seen.push(tier ?? "?");
      return { status: 200, body: next() };
    });
    open(server);
    for (const tier of TIERS) {
      const tile = await screen.findByTestId(bgTestid.puzzleTile(tier), undefined, SLOW);
      expect(tile).toHaveTextContent(`${tier === "easy" ? "Easy" : tier === "medium" ? "Medium" : "Hard"} puzzle`);
      expect(tile).toHaveTextContent("Win every fight.");
    }
    expect(seen.sort()).toEqual(["easy", "hard", "medium"]);
    expect(server.to("GET", "/api/battlegrounds/puzzles/next").map((call) => call.query.get("tier")).sort()).toEqual([
      "easy",
      "hard",
      "medium",
    ]);
  });

  it("carries no answer: no payload's puzzle holds one", async () => {
    const bodies: unknown[] = [];
    const server = serve((tier) => {
      const body = next();
      bodies.push(body);
      expect(tier).not.toBeNull();
      return { status: 200, body };
    });
    open(server);
    await screen.findByTestId(bgTestid.puzzleTile("easy"), undefined, SLOW);
    await waitFor(() => expect(bodies.length).toBe(3), SLOW);
    for (const body of bodies) {
      const held = (body as ReturnType<typeof next>).puzzle.puzzle as unknown as Record<string, unknown>;
      for (const key of ["solution", "told", "lessons", "why", "proof"]) {
        expect(held[key], key).toBeUndefined();
      }
    }
  });

  it("a tier that is not ready says so and tries again", async () => {
    let down = true;
    const server = serve((tier) => {
      if (down && tier === "medium") return { status: 503, body: { error: { code: "unavailable", message: "No puzzle is ready." } } };
      return { status: 200, body: next() };
    });
    open(server);
    await screen.findByTestId(bgTestid.puzzleFailed, undefined, SLOW);
    down = false;
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    await screen.findByTestId(bgTestid.puzzleTile("medium"), undefined, SLOW);
  });

  it("signed out, it asks for an account and reads no puzzle", async () => {
    const server = serve(() => ({ status: 200, body: next() }));
    at(paths.battlegroundsPuzzles);
    render(<App />);
    await waitFor(() => expect(window.location.pathname).toBe(paths.login), SLOW);
    expect(server.to("GET", "/api/battlegrounds/puzzles/next")).toEqual([]);
  });
});
