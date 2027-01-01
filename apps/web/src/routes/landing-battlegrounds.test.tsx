// R9961000: the homescreen's hand is Battlegrounds cards as often as the player's finished games were Battlegrounds.

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { landingFanCardTestid, landingTestid } from "../auth/testids.ts";
import { bgEntry } from "../battlegrounds/content.ts";
import { bgFace } from "../battlegrounds/face.ts";
import { resetCardDetailPrefetchForTests } from "../cards/inspect/cardDetailChunk.ts";
import { INSPECT_CLOSE, INSPECT_SHEET } from "../cards/inspect/testids.ts";
import { noteBattlegroundsOpen } from "../net/battlegroundsOpen.ts";
import { unsaved } from "../stats/battlegroundsTally.ts";
import {
  BATTLEGROUNDS_FAN_WAIT_MS,
  BATTLEGROUNDS_TALLY_KEY,
  BATTLEGROUNDS_TALLY_VERSION,
  PLAYER_STATS_KEY,
  PLAYER_STATS_VERSION,
  ROTATION_INTERVAL_MS,
} from "../stats/config.ts";
import { dropPlayerStatsCache } from "../stats/store.ts";
import { seeded } from "../test/random.ts";
import { setReducedMotion } from "../test/setup.ts";
import { at, jsonResponse } from "../test/stubServer.ts";
import { corePool, dealLandingFan, EVEN, favoringFullArt, FAN_FACES, type RandomSource } from "./landingFan.ts";
import LandingRoute from "./landing.tsx";

/** How often the Battlegrounds hand's code was asked for: once a module is in, no later test can count it again. */
const loads = vi.hoisted(() => ({ count: 0 }));
vi.mock("../battlegrounds/landingFan.ts", async (importOriginal) => {
  loads.count += 1;
  return await importOriginal();
});

const SLOW = { timeout: 5_000 } as const;
const CONSTANTS = "/api/battlegrounds/constants";

/** The device's finished games of each kind. */
function played(battlegrounds: number, cards: number): void {
  window.localStorage.setItem(BATTLEGROUNDS_TALLY_KEY, JSON.stringify({ v: BATTLEGROUNDS_TALLY_VERSION, games: battlegrounds, open: [] }));
  window.localStorage.setItem(PLAYER_STATS_KEY, JSON.stringify({ v: PLAYER_STATS_VERSION, games: cards, wins: 0, losses: 0, draws: 0, cards: {} }));
  dropPlayerStatsCache();
}

/** The server's switch, asked by a visitor: its answer, or none. */
function serve(answer: "open" | "closed" | "failed" | "hang"): ReturnType<typeof vi.fn> {
  const fetch = vi.fn((input: unknown) => {
    const url = typeof input === "string" ? input : String((input as URL).href ?? input);
    if (url.endsWith(CONSTANTS)) {
      if (answer === "hang") return new Promise<Response>(() => {});
      if (answer === "failed") return Promise.reject(new TypeError("Failed to fetch"));
      if (answer === "open") return Promise.resolve(jsonResponse(200, { open: true }));
    }
    return Promise.resolve(jsonResponse(404, { error: { code: "not_found", message: "no" } }));
  });
  vi.stubGlobal("fetch", fetch);
  return fetch;
}

/** A source whose first draw, the roll's, is `roll`. */
function rolling(roll: number): RandomSource & { draws: () => number } {
  const rest = seeded(11);
  let draws = 0;
  const random = (): number => {
    draws += 1;
    return draws === 1 ? roll : rest();
  };
  return Object.assign(random, { draws: () => draws });
}

const fan = (): HTMLElement => screen.getByTestId(landingTestid.fan);
const slot = (index: number): HTMLElement => screen.getByTestId(landingFanCardTestid(index));
const shown = (): string[] => Array.from({ length: FAN_FACES }, (_, index) => slot(index).getAttribute("data-def-id") ?? "");

async function dealtAs(kind: "cards" | "battlegrounds"): Promise<void> {
  await waitFor(() => {
    expect(fan()).toHaveAttribute("data-kind", kind);
  }, SLOW);
}

/** Lets the import and the read land, with the page's timers faked. */
async function land(): Promise<void> {
  await act(async () => {
    await vi.dynamicImportSettled();
  });
  await act(async () => {
    await vi.advanceTimersByTimeAsync(0);
  });
}

const fakeTimers = (): void => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval"] });
};

const advance = async (ms: number): Promise<void> => {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
};

beforeEach(() => {
  window.localStorage.clear();
  dropPlayerStatsCache();
  unsaved.games = 0;
  resetCardDetailPrefetchForTests();
  noteBattlegroundsOpen(null);
  setReducedMotion(false);
  at("/");
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("R9961000 the share of visits", () => {
  // First in the file, before anything has loaded the module.
  it("R9961000 with no games or no Battlegrounds games it deals the same hand as before and loads and asks nothing", () => {
    for (const cards of [0, 4]) {
      played(0, cards);
      const fetch = serve("open");
      const random = seeded(3);
      render(<LandingRoute random={random} />);
      expect(fan()).toHaveAttribute("data-kind", "cards");
      expect(shown()).toEqual(dealLandingFan(seeded(3), corePool(), favoringFullArt(EVEN, true), true).map(({ def }) => def.id));
      expect(fetch.mock.calls.map(([url]) => String(url)).filter((url) => url.endsWith(CONSTANTS))).toEqual([]);
      cleanup();
    }
    expect(loads.count).toBe(0);
  });

  it("R9961000 with a fixed source the fan is Battlegrounds at the share: 0, 7 of 10 (just under and at 0.7), 10 of 10", async () => {
    noteBattlegroundsOpen(true);
    serve("open");
    const visits = [
      { battlegrounds: 0, cards: 10, roll: 0, kind: "cards" },
      { battlegrounds: 7, cards: 3, roll: 0.6999, kind: "battlegrounds" },
      { battlegrounds: 7, cards: 3, roll: 0.7, kind: "cards" },
      { battlegrounds: 10, cards: 0, roll: 0.9999, kind: "battlegrounds" },
    ] as const;
    for (const visit of visits) {
      played(visit.battlegrounds, visit.cards);
      render(<LandingRoute random={rolling(visit.roll)} />);
      await dealtAs(visit.kind);
      expect(shown().every((id) => bgEntry(id) !== null), JSON.stringify(visit)).toBe(visit.kind === "battlegrounds");
      expect(slot(2)).toHaveAttribute("data-radiant", "true");
      cleanup();
    }
  });

  it("R9961000 with the mode off, unanswered or failing, the fan is the card game's", async () => {
    played(10, 0);
    // Known off: no roll, no request.
    noteBattlegroundsOpen(false);
    const closed = serve("closed");
    const random = rolling(0);
    render(<LandingRoute random={random} />);
    expect(fan()).toHaveAttribute("data-kind", "cards");
    expect(closed).not.toHaveBeenCalled();
    cleanup();

    for (const answer of ["closed", "failed"] as const) {
      noteBattlegroundsOpen(null);
      const fetch = serve(answer);
      render(<LandingRoute random={rolling(0)} />);
      await dealtAs("cards");
      expect(shown().filter((id) => bgEntry(id) !== null)).toEqual([]);
      expect(fetch.mock.calls.filter(([url]) => String(url).endsWith(CONSTANTS))).toHaveLength(1);
      cleanup();
    }

    noteBattlegroundsOpen(null);
    serve("hang");
    fakeTimers();
    render(<LandingRoute random={rolling(0)} />);
    await land();
    await advance(BATTLEGROUNDS_FAN_WAIT_MS - 1);
    expect(fan()).not.toHaveAttribute("data-kind");
    await advance(1);
    expect(fan()).toHaveAttribute("data-kind", "cards");
    // A yes that comes late changes nothing.
    act(() => noteBattlegroundsOpen(true));
    expect(fan()).toHaveAttribute("data-kind", "cards");
  });

  it("R9961000 a visitor's roll asks the server, and a yes deals Battlegrounds", async () => {
    played(10, 0);
    serve("open");
    render(<LandingRoute random={rolling(0)} />);
    await dealtAs("battlegrounds");
  });

  it("R9961000 a mode closed under a Battlegrounds hand deals the card game's", async () => {
    played(10, 0);
    noteBattlegroundsOpen(true);
    serve("open");
    render(<LandingRoute random={rolling(0)} />);
    await dealtAs("battlegrounds");
    act(() => noteBattlegroundsOpen(false));
    expect(fan()).toHaveAttribute("data-kind", "cards");
    expect(shown().filter((id) => bgEntry(id) !== null)).toEqual([]);
  });
});

describe("R9961000 the hand once dealt", () => {
  it("R639 a hand dealt just after the page mounts waits a whole interval before its first swap", async () => {
    played(10, 0);
    serve("hang");
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval", "Date"] });
    render(<LandingRoute random={rolling(0)} />);
    await land();
    await advance(50);
    expect(fan()).not.toHaveAttribute("data-kind");
    act(() => noteBattlegroundsOpen(true));
    expect(fan()).toHaveAttribute("data-kind", "battlegrounds");
    expect(screen.queryByTestId(landingTestid.fanLeaving)).toBeNull();
    const dealt = shown();
    await advance(ROTATION_INTERVAL_MS - 1);
    expect(shown()).toEqual(dealt);
    await advance(1);
    expect(shown()).not.toEqual(dealt);
  });

  it("R9961000 a swap never mixes the two kinds, whatever the tally does mid-visit", async () => {
    noteBattlegroundsOpen(true);
    serve("open");
    for (const [battlegrounds, after] of [[10, [0, 30]], [0, [30, 0]]] as const) {
      played(battlegrounds, 3);
      fakeTimers();
      render(<LandingRoute random={rolling(0)} />);
      await land();
      const kind = battlegrounds > 0 ? "battlegrounds" : "cards";
      expect(fan()).toHaveAttribute("data-kind", kind);
      const first = shown();
      const tiers = first.map((id) => bgEntry(id)?.entry.tier);
      played(after[0], after[1]);
      for (let swap = 0; swap < 2 * FAN_FACES; swap += 1) {
        await advance(ROTATION_INTERVAL_MS);
        expect(fan()).toHaveAttribute("data-kind", kind);
        expect(shown().map((id) => bgEntry(id)?.entry.tier !== undefined)).toEqual(Array.from({ length: FAN_FACES }, () => kind === "battlegrounds"));
        if (kind === "battlegrounds") expect(shown().map((id) => bgEntry(id)?.entry.tier)).toEqual(tiers);
        for (const ghost of screen.queryAllByTestId(landingTestid.fanLeaving)) {
          expect(bgEntry(ghost.getAttribute("data-def-id") ?? "") !== null).toBe(kind === "battlegrounds");
        }
      }
      expect(shown()).not.toEqual(first);
      cleanup();
      vi.useRealTimers();
    }
  });

  it("R9961000 opening a card shows its Battlegrounds text and stats, and the fan holds until it closes", async () => {
    played(10, 0);
    noteBattlegroundsOpen(true);
    serve("open");
    fakeTimers();
    render(<LandingRoute random={rolling(0)} />);
    await land();
    const first = shown();
    const face = bgFace({ id: first[0] ?? "", radiant: false });
    if (face === null) throw new Error("the first card has a face");

    fireEvent.click(slot(0));
    const sheet = screen.getByTestId(INSPECT_SHEET);
    expect(sheet).toHaveAttribute("aria-label", face.name);
    for (const line of face.text.full.split("\n")) expect(sheet.textContent?.replace(/\s+/g, "")).toContain(line.replace(/\*|\s+/g, ""));
    expect(within(sheet).getAllByText(String(face.stats?.attack)).length).toBeGreaterThan(0);
    expect(within(sheet).getAllByText(String(face.stats?.health)).length).toBeGreaterThan(0);
    expect(screen.queryByTestId("card-detail")).toBeNull();

    // The sheet's scrim and focus end the pointer's and the focus's hold; the sheet holds by itself.
    fireEvent.mouseLeave(fan());
    fireEvent.blur(slot(0));
    await advance(3 * ROTATION_INTERVAL_MS);
    expect(shown()).toEqual(first);
    expect(screen.getByTestId(INSPECT_SHEET)).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(INSPECT_CLOSE));
    fireEvent.mouseLeave(fan());
    fireEvent.blur(slot(0));
    await advance(ROTATION_INTERVAL_MS);
    expect(shown()).not.toEqual(first);
  });
});
