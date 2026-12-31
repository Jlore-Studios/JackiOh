// B13 (DR14 part D, #2705): `/dungeon` and `/dungeon/stats`, in the route table and the shell. The hub's
// and command menu's links are proved beside theirs; the screens of parts E, F and G are stand-ins.

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import { chunkAt, prefetchRoute, resetRoutePrefetchForTests, routeChunks } from "../routes/chunks.tsx";
import { canonicalUrlFor, documentTitleFor } from "../net/head.ts";
import { paths } from "../net/navigate.ts";
import { jsonResponse, at } from "../test/stubServer.ts";
import { __resetDungeonForTests } from "./store.ts";
import { dungeonTestid } from "./testids.ts";
import { resetBindings } from "./test/fixtures.ts";

vi.mock("../wasm/index.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  ...(await import("./test/fixtures.ts")).wasmBindings,
}));
vi.mock("./fight/FightScreen.tsx", () => ({ FightScreen: (): null => null }));
vi.mock("./map/RunScreen.tsx", () => ({ RunScreen: (): null => null }));
vi.mock("./stats/DungeonStats.tsx", () => ({
  DungeonStats: () => <p data-testid="stand-in-stats">Dungeon stats</p>,
}));

const { App } = await import("../main.tsx");

// The screens' code in before the renders: on a loaded runner a cold transform alone outlasted
// `findByTestId`'s wait (#4210's `web (unit 1/8)`).
beforeAll(() => Promise.all([routeChunks.dungeon.load(), routeChunks.stats.load()]));

beforeEach(() => {
  window.localStorage.clear();
  __resetDungeonForTests();
  resetBindings();
  resetRoutePrefetchForTests();
  // The Sandbox needs no session.
  vi.stubGlobal(
    "fetch",
    vi.fn(() => Promise.resolve(jsonResponse(401, { error: { code: "unauthorized", message: "Sign in first." } }))),
  );
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  at("/");
});

describe("B13 the Dungeon run's route", () => {
  it("B13 /dungeon and /dungeon/stats open their chunks and have non-404 titles", async () => {
    expect(paths.dungeon).toBe("/dungeon");
    expect(paths.dungeonStats).toBe("/dungeon/stats");

    expect(chunkAt(paths.dungeon)).toBe("dungeon");
    expect(chunkAt(`${paths.dungeon}/`)).toBe("dungeon");
    expect(chunkAt(paths.dungeonStats)).toBe("stats");
    expect(chunkAt(`${paths.dungeonStats}?x=1`)).toBe("stats");
    const load = vi.spyOn(routeChunks.dungeon, "load");
    prefetchRoute(paths.dungeon);
    expect(load).toHaveBeenCalledTimes(1);

    expect(documentTitleFor(paths.dungeon)).toBe("Dungeon run · JackiOh");
    expect(documentTitleFor(paths.dungeonStats)).toBe("Dungeon run statistics · JackiOh");
    expect(canonicalUrlFor(paths.dungeon, "https://jackioh.example")).toBe("https://jackioh.example/dungeon");
    expect(canonicalUrlFor(paths.dungeonStats, "https://jackioh.example")).toBe("https://jackioh.example/dungeon/stats");
    expect(documentTitleFor("/dungeon/extra")).toContain("Page not found");
  });

  it("B13 /dungeon opens the Dungeon run screen, with no account", async () => {
    at(paths.dungeon);
    render(<App />);

    expect(await screen.findByTestId(dungeonTestid.start)).toBeInTheDocument();
    expect(screen.getByTestId(dungeonTestid.screen)).toBeInTheDocument();
    expect(window.location.pathname).toBe("/dungeon");
    expect(document.title).toBe("Dungeon run · JackiOh");
  });

  it("B13 R10561000 /dungeon/stats opens the Dungeon run's tab of /stats, with no account", async () => {
    at(paths.dungeonStats);
    render(<App />);

    expect(await screen.findByTestId("stand-in-stats")).toBeInTheDocument();
    expect(screen.queryByTestId(dungeonTestid.start)).toBeNull();
    expect(window.location.pathname + window.location.search).toBe("/stats?game=dungeon");
    expect(document.title).toBe("Statistics · JackiOh");
  });
});
