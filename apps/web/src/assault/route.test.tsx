import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterAll, afterEach, beforeAll, beforeEach, expect, it, vi } from "vitest";

import type { AssaultContent, AssaultFile } from "@jackioh/run";

import { canonicalUrlFor, documentTitleFor } from "../net/head.ts";
import { paths } from "../net/navigate.ts";
import { chunkAt, prefetchRoute, resetRoutePrefetchForTests, routeChunks } from "../routes/chunks.tsx";
import { at, jsonResponse } from "../test/stubServer.ts";
import { catalogVersion } from "../wasm/index.ts";
import { ASSAULT_ATTEMPT_KEY, ASSAULT_RECORDS_KEY, ASSAULT_STORAGE_VERSION } from "./config.ts";
import { __resetAssaultForTests } from "./store.ts";
import { assaultTestid } from "./testids.ts";
import { CONTENT, RECORD, bindingFixtures, resetBindings } from "./test/fixtures.ts";

vi.mock("../wasm/index.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  ...(await import("./test/fixtures.ts")).bindingFixtures,
}));

const { App } = await import("../main.tsx");

beforeAll(() => routeChunks.assault.load());

beforeEach(() => {
  at("/");
  window.localStorage.clear();
  __resetAssaultForTests();
  resetBindings();
  resetRoutePrefetchForTests();
  vi.stubGlobal(
    "fetch",
    vi.fn(() => Promise.resolve(jsonResponse(401, { error: { code: "unauthorized", message: "Sign in first." } }))),
  );
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

afterAll(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  __resetAssaultForTests();
  at("/");
});

it("/tower/infinite-assault opens the day screen with no account", async () => {
  at(paths.towerInfiniteAssault);
  render(<App />);

  expect(await screen.findByTestId(assaultTestid.page)).toBeInTheDocument();
  expect(screen.getByTestId(assaultTestid.start)).toBeInTheDocument();
  expect(window.location.pathname).toBe("/tower/infinite-assault");
  expect(document.title).toBe("Infinite Assault · JackiOh");
});

it("R8350000 /tower shows the version picker listing Infinite Assault, and picking it opens today's day screen", async () => {
  at(paths.tower);
  render(<App />);

  const picker = await screen.findByTestId(assaultTestid.picker);
  expect(picker).toHaveTextContent("Infinite Assault");
  expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("The Tower");
  expect(screen.getAllByRole("listitem")).toHaveLength(1);
  expect(screen.queryByTestId(assaultTestid.start)).toBeNull();
  expect(window.location.pathname).toBe("/tower");
  expect(document.title).toBe("The Tower · JackiOh");

  fireEvent.click(screen.getByTestId(assaultTestid.version("infinite-assault")));
  expect(await screen.findByTestId(assaultTestid.start)).toBeInTheDocument();
  expect(screen.getByTestId(assaultTestid.level(1))).toBeInTheDocument();
  expect(window.location.pathname).toBe("/tower/infinite-assault");
});

it("R8350001 /assault is kept and redirects to the Infinite Assault day screen", async () => {
  at(paths.assault);
  render(<App />);

  expect(await screen.findByTestId(assaultTestid.start)).toBeInTheDocument();
  expect(window.location.pathname).toBe("/tower/infinite-assault");
});

it("the Tower's paths name their tab and canonical link", () => {
  expect(documentTitleFor(paths.tower)).toBe("The Tower · JackiOh");
  expect(documentTitleFor(paths.towerInfiniteAssault)).toBe("Infinite Assault · JackiOh");
  expect(canonicalUrlFor(paths.tower, "https://jackioh.example")).toBe("https://jackioh.example/tower");
  expect(canonicalUrlFor(paths.towerInfiniteAssault, "https://jackioh.example")).toBe("https://jackioh.example/tower/infinite-assault");
  expect(documentTitleFor("/tower/extra")).toContain("Page not found");
});

it("chunkAt maps the Tower's paths and /assault to one chunk, and prefetch starts it", () => {
  for (const path of [paths.assault, paths.tower, paths.towerInfiniteAssault]) {
    expect(chunkAt(path), path).toBe("assault");
    expect(chunkAt(`${path}?day=1`), path).toBe("assault");
  }
  const load = vi.spyOn(routeChunks.assault, "load");
  prefetchRoute(paths.tower);
  expect(load).toHaveBeenCalledTimes(1);
  expect(bindingFixtures.assaultContent).not.toHaveBeenCalled();
});

it("R4581000 Try again after the week turns starts the new week's attempt on the current content", async () => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date("2026-11-30T00:05:00Z"));
  const olderContent: AssaultContent = { ...CONTENT, doctrines: [] };
  bindingFixtures.assaultContentAt.mockReturnValue(olderContent);
  const lost: AssaultFile = {
    version: "an-older-catalog",
    setup: { date: "2026-11-29", deck: ["core-003", "core-004"], source: "dayDeck", startLevel: 1, attempt: 1 },
    record: { date: "2026-11-29", best: 4, checkpoints: [2, 4], attempts: 0, repelledOn: null },
    actions: [{ kind: "fight" }, { kind: "fightOver", won: false, turns: 3 }],
  };
  const today = { ...RECORD, date: "2026-11-30", checkpoints: [2], attempts: 2 };
  window.localStorage.setItem(ASSAULT_ATTEMPT_KEY, JSON.stringify({ v: ASSAULT_STORAGE_VERSION, file: lost }));
  window.localStorage.setItem(ASSAULT_RECORDS_KEY, JSON.stringify({ v: ASSAULT_STORAGE_VERSION, days: { [today.date]: today } }));
  at(paths.towerInfiniteAssault);
  render(<App />);

  fireEvent.click(await screen.findByRole("button", { name: "Try again" }));
  expect(bindingFixtures.assaultDay, "the lost attempt folded on its own date and content").toHaveBeenCalledWith("2026-11-29", olderContent);

  expect(screen.getByTestId(assaultTestid.briefing)).toBeInTheDocument();
  expect(bindingFixtures.assaultDay).toHaveBeenLastCalledWith("2026-11-30", CONTENT);
  expect(bindingFixtures.assaultDayDeck).toHaveBeenLastCalledWith("2026-11-30");
  const kept = JSON.parse(window.localStorage.getItem(ASSAULT_ATTEMPT_KEY) ?? "null") as { file: AssaultFile };
  expect(kept.file).toEqual({
    version: catalogVersion(),
    setup: { date: "2026-11-30", deck: ["core-001", "core-002"], source: "dayDeck", startLevel: 2, attempt: 3 },
    record: today,
    actions: [],
  });
});
