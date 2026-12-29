// #778: the screens that never call the engine paint without waiting for its WebAssembly module, and
// every other screen waits for it in the route table's `EngineGate` (`main.tsx`). `main.tsx` is
// imported once the `wasm/index.ts` mock is in place, so everything it imports reaches it.

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { inviteTestid, landingFanCardTestid, landingTestid, loginTestid, resetTestid, shellTestid } from "../auth/testids.ts";
import { dailyTestid } from "../daily/testids.ts";
import { testid } from "../game/contract.ts";
import { WORKSHOP } from "../game/deckbuilder/testids.ts";
import { decksResponse } from "../game/deckbuilder/testkit.ts";
import { puzzlesTestid } from "../puzzles/testids.ts";
import { PLAYER_STATS_KEY, PLAYER_STATS_VERSION } from "../stats/config.ts";
import { STAGE_INSTANCE_ID } from "../stats/showcaseStage.ts";
import { dropPlayerStatsCache } from "../stats/store.ts";
import { expectSkeleton } from "../test/skeleton.ts";
import { at, jsonResponse, signIn } from "../test/stubServer.ts";

/** One `loadWasm()` download, settled by the test. */
type Download = { promise: Promise<void>; resolve: () => void; reject: (cause: Error) => void };

function download(): Download {
  let resolve: () => void = () => undefined;
  let reject: (cause: Error) => void = () => undefined;
  const promise = new Promise<void>((done, fail) => {
    resolve = done;
    reject = fail;
  });
  return { promise, resolve, reject };
}

/** Whether the module has arrived: until it has, every entry point throws. */
let arrived = false;
let current = download();
let downloads = 0;

/** The loader and its probes keep their own meaning; everything else waits for `arrived`. */
const LOADER = new Set(["loadWasm", "loadWasmSync", "wasmLoaded", "whenWasmLoaded"]);

vi.doMock("../wasm/index.ts", async (importOriginal) => {
  const actual = await importOriginal<Record<string, unknown>>();
  const mocked: Record<string, unknown> = { ...actual };
  for (const [name, value] of Object.entries(actual)) {
    if (LOADER.has(name) || typeof value !== "function") continue;
    const real = value as (...args: unknown[]) => unknown;
    mocked[name] = (...args: unknown[]): unknown => {
      if (!arrived) throw new Error(`the engine is not loaded: ${name} was called before loadWasm() resolved`);
      return real(...args);
    };
  }
  mocked["wasmLoaded"] = (): boolean => arrived;
  mocked["loadWasm"] = (): Promise<void> => {
    downloads += 1;
    return arrived ? Promise.resolve() : current.promise;
  };
  return mocked;
});

const wasm = await import("../wasm/index.ts");
const { App } = await import("../main.tsx");
const { routeChunks } = await import("./chunks.tsx");
// After the mock, like `main.tsx`: a static import would load the real module before `doMock`.
const { commandEntryTestid, commandMenuTestid } = await import("./CommandMenu.tsx");
const { CosmeticLook } = await import("../collection/CosmeticLook.tsx");
const { deferSceneDataForTests } = await import("../cards/art/sceneLoader.ts");
const { WhenEngineReady } = await import("../wasm/WhenEngineReady.tsx");
const { engineHold, landingHold } = await import("../wasm/bootHold.ts");
const { notFoundTestid } = await import("../notfound/NotFoundPlay.tsx");

async function arrive(): Promise<void> {
  await act(async () => {
    arrived = true;
    current.resolve();
    await current.promise;
  });
}

/** The held download fails; the next `loadWasm()` starts another, as the real one does. */
async function fail(): Promise<void> {
  const failing = current;
  current = download();
  await act(async () => {
    failing.reject(new Error("Failed to fetch /assets/jackioh_wasm_bg.wasm"));
    await failing.promise.catch(() => undefined);
  });
}

// the stubbed server

/** Stub `/api/auth/me` and the reads `/decks` makes, for one account status. */
function serveAs(status: "pending" | "active"): void {
  vi.stubGlobal(
    "fetch",
    vi.fn((input: unknown) => {
      const url = String(input);
      if (url.endsWith("/api/auth/me")) {
        return Promise.resolve(
          jsonResponse(200, {
            profile: { id: "profile-1", status },
            needsInviteCode: status === "pending",
            emailVerified: true,
            currentMatchId: null,
            email: "player@example.test",
          }),
        );
      }
      if (url.endsWith("/api/codes/status")) {
        return Promise.resolve(jsonResponse(200, { redemptionEnabled: true, retryAfterMs: 0 }));
      }
      if (url.endsWith("/api/catalog")) {
        return Promise.resolve(jsonResponse(200, { version: "v1", defs: {} }));
      }
      if (url.endsWith("/api/decks")) return Promise.resolve(jsonResponse(200, decksResponse([], [], "v1")));
      if (url.endsWith("/api/collection")) {
        return Promise.resolve(jsonResponse(200, { catalogVersion: "v1", entries: [] }));
      }
      return Promise.resolve(
        jsonResponse(404, { error: { code: "not_found", message: `no stub for ${url}` } }),
      );
    }),
  );
}

/** A lazily-imported route chunk plus a stubbed round trip can outrun testing-library's 1 s default. */
const SLOW = { timeout: 5_000 } as const;

beforeEach(() => {
  arrived = false;
  current = download();
  downloads = 0;
  window.localStorage.clear();
  at("/");
});

afterEach(() => {
  cleanup();
  engineHold.release();
  landingHold.release();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

// the screens that never call the engine

describe("#778 the screens that never call the engine", () => {
  it("#778 the mock holds: before the module arrives its entry points throw", () => {
    expect(wasm.wasmLoaded()).toBe(false);
    expect(() => wasm.catalogVersion()).toThrow(/not loaded/u);
  });

  it.each([
    ["/", landingTestid.root],
    ["/login", loginTestid.form],
    ["/reset-password", resetTestid.screen],
    ["/privacy", "privacy-screen"],
    ["/terms", "terms-screen"],
  ])("#778 %s paints while the module is still loading", async (path, testId) => {
    serveAs("active");
    at(path);
    render(<App />);

    expect(await screen.findByTestId(testId, undefined, SLOW)).toBeTruthy();
    expect(screen.queryByTestId(shellTestid.engineLoading)).toBeNull();
    expect(screen.queryByTestId(shellTestid.loadFailed)).toBeNull();
    expect(arrived).toBe(false);
  });

  it("#778 / after a played game keeps its screen while the module is still loading, and draws the showcased card once it is in", async () => {
    // A game played (the e2e of R765 plays one, then visits `/`): the landing shows "Your table" with a card
    // whose face the module works out, which it cannot do before it has arrived.
    window.localStorage.setItem(
      PLAYER_STATS_KEY,
      JSON.stringify({
        v: PLAYER_STATS_VERSION,
        games: 1,
        wins: 1,
        losses: 0,
        draws: 0,
        cards: { "core-004": { seen: 1, played: 5, playedInWin: 5 } },
      }),
    );
    dropPlayerStatsCache();
    signIn();
    serveAs("active");
    at("/");
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    render(<App />);

    expect(await screen.findByTestId(landingTestid.stats, undefined, SLOW)).toBeTruthy();
    expect(screen.getByTestId(landingTestid.root)).toBeTruthy();
    expect(screen.queryByTestId(shellTestid.loadFailed)).toBeNull();
    // The showcase's code arrives long before the module does (a cached chunk against a 2 MB download).
    await act(async () => {
      await import("../stats/TableShowcase.tsx");
    });
    expect(screen.getByTestId(landingTestid.root)).toBeTruthy();
    expect(screen.queryByTestId(shellTestid.loadFailed)).toBeNull();
    expect(screen.queryByTestId(testid.card(STAGE_INSTANCE_ID))).toBeNull();

    await arrive();

    const card = await screen.findByTestId(testid.card(STAGE_INSTANCE_ID), undefined, SLOW);
    expect(card.querySelector(".cf")).not.toBeNull();
    expect(screen.queryByTestId(shellTestid.loadFailed)).toBeNull();
  });

  it("#778 a face drawn where no gate waits for the module stands aside until it is in", async () => {
    // The shop's pack reveal and cosmetic samples are such places (#1577); `WhenEngineReady` and `CosmeticLook`
    // work a face out only when the module has arrived, and throw nothing before.
    const worked: string[] = [];
    const { container } = render(
      <>
        <WhenEngineReady fallback={<p data-testid="waiting">waiting</p>}>
          {() => {
            worked.push(wasm.catalogVersion());
            return <p data-testid="drawn">drawn</p>;
          }}
        </WhenEngineReady>
        <CosmeticLook id="foil-holo-sweep" cardId="core-004" />
      </>,
    );

    expect(screen.getByTestId("waiting")).toBeTruthy();
    expect(screen.queryByTestId("drawn")).toBeNull();
    expect(worked).toEqual([]);
    expect(container.querySelector(".cf")).toBeNull();

    await arrive();

    expect(await screen.findByTestId("drawn")).toBeTruthy();
    expect(screen.queryByTestId("waiting")).toBeNull();
    expect(worked).toHaveLength(1);
    await waitFor(() => {
      expect(container.querySelector(".cf")).not.toBeNull();
    });
  });

  it("#9112 a Starship cosmetic's look stands aside until the scene tables are in", async () => {
    // Its painter loads with them, and the shop draws the look behind no gate (#1577).
    const scene = deferSceneDataForTests();
    const { container } = render(<CosmeticLook id="starship-hull-stinkyscape" cardId={null} />);
    expect(container.querySelector(".collection-starship")).toBeNull();

    await arrive();
    expect(container.querySelector(".collection-starship")).toBeNull();

    await act(async () => {
      await scene.resolve();
    });
    await waitFor(() => {
      expect(container.querySelector(".collection-starship")?.getAttribute("src")).toMatch(/^data:image\/svg\+xml,/u);
    });
  });

  it("#778 /invite shows a pending account the code screen while the module is still loading", async () => {
    signIn();
    serveAs("pending");
    at("/invite");
    render(<App />);

    expect(await screen.findByTestId(inviteTestid.input, undefined, SLOW)).toBeTruthy();
    expect(window.location.pathname).toBe("/invite");
    expect(screen.queryByTestId(shellTestid.engineLoading)).toBeNull();
  });

  it("R9337000 /puzzles and /puzzles/leaderboards draw while the module is still loading", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn((input: unknown) => {
        const url = String(input);
        if (url.includes("/api/puzzles/daily")) return Promise.resolve(jsonResponse(200, { day: "2026-12-23", puzzles: [] }));
        if (url.includes("/api/puzzles/leaderboards")) {
          const rows = [{ profileId: "p-1", username: "Ann#1", rank: 1, value: 1_640, you: false }];
          return Promise.resolve(jsonResponse(200, { board: "rating", tab: "all", rows, nextAfter: null, you: null }));
        }
        return Promise.resolve(jsonResponse(404, { error: { code: "not_found", message: `no stub for ${url}` } }));
      }),
    );
    for (const [path, testId] of [
      ["/puzzles", puzzlesTestid.hub],
      ["/puzzles/leaderboards", puzzlesTestid.boardRow],
    ] as const) {
      at(path);
      render(<App />);
      expect(await screen.findByTestId(testId, undefined, SLOW)).toBeTruthy();
      expect(screen.queryByTestId(shellTestid.engineLoading)).toBeNull();
      expect(screen.queryByTestId(shellTestid.loadFailed)).toBeNull();
      cleanup();
      at("/");
    }
    expect(arrived).toBe(false);
  });

  it("R9337000 /puzzles asks for the engine's module as it mounts", async () => {
    serveAs("active");
    at("/puzzles");
    render(<App />);
    await waitFor(() => {
      expect(downloads).toBeGreaterThan(0);
    });
    expect(arrived).toBe(false);
  });

  it("#4180 the entry screens import and render without the module, and the menu opens card-free", async () => {
    // Every catalog read waits for the module (`game/currentCatalog.ts` throws before it loads),
    // so the landing, the lost card and the command menu must all stand aside until it is in.
    serveAs("active");
    for (const path of ["/", "/nowhere"]) {
      at(path);
      render(<App />);
      fireEvent.keyDown(window, { key: "k", ctrlKey: true });
      expect(await screen.findByTestId(commandMenuTestid.dialog, undefined, SLOW)).toBeTruthy();
      expect(screen.getByTestId(commandEntryTestid("action-new-deck"))).toBeTruthy();
      expect(screen.queryByTestId(shellTestid.loadFailed)).toBeNull();
      cleanup();
      at("/");
    }
    expect(arrived).toBe(false);
  });
});

// R9647000: `/` before the boot has started the engine (`wasm/engineStart.ts`, whose own test holds when it does)

describe("R9647000 / while the boot holds the engine", () => {
  it("R9647000 the landing asks for no engine while the boot holds it, then deals its fan", async () => {
    serveAs("active");
    engineHold.hold();
    landingHold.hold();
    render(<App />);
    expect(await screen.findByTestId(landingTestid.root, undefined, SLOW)).toBeTruthy();
    // The one card back the fan has always drawn before its cards are in.
    expect(screen.getByTestId(landingFanCardTestid(0)).className).toContain("landing-fan-card--back");
    expect(downloads).toBe(0);

    act(() => {
      engineHold.release();
    });
    expect(downloads).toBeGreaterThan(0);
    await arrive();
    await waitFor(() => {
      expect(screen.getByTestId(landingFanCardTestid(0)).className).toContain("landing-fan-card--face");
    }, SLOW);
  });

  it("R9647000 Play before the engine has started asks for it at once", async () => {
    signIn();
    serveAs("active");
    engineHold.hold();
    landingHold.hold();
    render(<App />);
    fireEvent.click(await screen.findByTestId(landingTestid.play, undefined, SLOW), { button: 0 });
    expect(window.location.pathname).toBe("/play");
    await waitFor(() => {
      expect(downloads).toBeGreaterThan(0);
    });
    expect(arrived).toBe(false);
  });
});

// #7429: an engine-free screen whose module did not load

/** Waits until every reader on the screen has asked for the held download, so `fail()` reaches them all. */
async function asked(): Promise<void> {
  await waitFor(() => {
    expect(downloads).toBeGreaterThan(0);
  });
}

describe("#7429 an engine-free screen whose module did not load", () => {
  it("#7429 a face drawn where no gate waits shows the notice, and one Try again draws every face", async () => {
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    const { container } = render(
      <>
        <WhenEngineReady fallback={<p data-testid="waiting">waiting</p>}>
          {() => <p data-testid="drawn">drawn</p>}
        </WhenEngineReady>
        <CosmeticLook id="foil-holo-sweep" cardId="core-004" />
      </>,
    );
    await asked();

    await fail();

    expect(await screen.findAllByTestId(shellTestid.engineNotice)).toHaveLength(2);
    expect(screen.queryByTestId("waiting")).toBeNull();
    expect(screen.queryByTestId("drawn")).toBeNull();
    expect(container.querySelector(".cf")).toBeNull();

    const before = downloads;
    fireEvent.click(screen.getAllByTestId(shellTestid.engineNoticeRetry)[0] as HTMLElement);
    // Both readers ask again, not only the one whose button was pressed.
    await waitFor(() => {
      expect(downloads).toBe(before + 2);
    });
    expect(screen.queryByTestId(shellTestid.engineNotice)).toBeNull();
    expect(screen.getByTestId("waiting")).toBeTruthy();

    await arrive();

    expect(await screen.findByTestId("drawn")).toBeTruthy();
    await waitFor(() => {
      expect(container.querySelector(".cf")).not.toBeNull();
    });
    expect(screen.queryByTestId(shellTestid.engineNotice)).toBeNull();
  });

  it("#9112 a Starship cosmetic's look shows the notice when the download fails", async () => {
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    const { container } = render(<CosmeticLook id="starship-hull-stinkyscape" cardId={null} />);
    await asked();
    await fail();
    expect(await screen.findByTestId(shellTestid.engineNotice)).toBeTruthy();
    expect(container.querySelector(".collection-starship")).toBeNull();
  });

  it("#7429 a Try again that fails again keeps the notice", async () => {
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    render(
      <WhenEngineReady fallback={<p data-testid="waiting">waiting</p>}>
        {() => <p data-testid="drawn">drawn</p>}
      </WhenEngineReady>,
    );
    await asked();
    await fail();
    const before = downloads;
    fireEvent.click(await screen.findByTestId(shellTestid.engineNoticeRetry));
    await waitFor(() => {
      expect(downloads).toBeGreaterThan(before);
    });

    await fail();

    expect(await screen.findByTestId(shellTestid.engineNotice)).toBeTruthy();
    expect(screen.queryByTestId("drawn")).toBeNull();
  });

  it("#7429 / shows one notice in the fan's place, keeps the record, and its Try again deals the fan", async () => {
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    window.localStorage.setItem(
      PLAYER_STATS_KEY,
      JSON.stringify({
        v: PLAYER_STATS_VERSION,
        games: 1,
        wins: 1,
        losses: 0,
        draws: 0,
        cards: { "core-004": { seen: 1, played: 5, playedInWin: 5 } },
      }),
    );
    dropPlayerStatsCache();
    signIn();
    serveAs("active");
    at("/");
    render(<App />);
    expect(await screen.findByTestId(landingTestid.root, undefined, SLOW)).toBeTruthy();
    await asked();

    await fail();

    expect(await screen.findAllByTestId(shellTestid.engineNotice)).toHaveLength(1);
    expect(screen.queryByTestId(landingTestid.fan)).toBeNull();
    // "Your table" keeps its record rather than a second notice.
    expect(screen.getByTestId(landingTestid.stats).querySelector(".landing-stats-record")).not.toBeNull();

    fireEvent.click(screen.getByTestId(shellTestid.engineNoticeRetry));
    await arrive();

    expect(await screen.findByTestId(landingFanCardTestid(0), undefined, SLOW)).toBeTruthy();
    expect(screen.queryByTestId(shellTestid.engineNotice)).toBeNull();
  });

  it("#7429 the not-found page shows one notice, and its Try again draws the ways out", async () => {
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    serveAs("active");
    at("/nowhere");
    const { container } = render(<App />);
    expect(await screen.findByTestId(notFoundTestid.ways, undefined, SLOW)).toBeTruthy();
    await asked();

    await fail();

    expect(await screen.findAllByTestId(shellTestid.engineNotice)).toHaveLength(1);
    expect(container.querySelector(".not-found-way__side--face")?.childElementCount).toBe(0);

    fireEvent.click(screen.getByTestId(shellTestid.engineNoticeRetry));
    await arrive();

    await waitFor(() => {
      expect(container.querySelector(".not-found-way__side--face")?.childElementCount).toBeGreaterThan(0);
    });
    expect(screen.queryByTestId(shellTestid.engineNotice)).toBeNull();
  });
});

// a screen that calls the engine

describe("#778 a screen that calls the engine", () => {
  it("#778 /practice waits in the loading panel until the module is in", async () => {
    serveAs("active");
    at("/practice");
    render(<App />);

    expect(await screen.findByTestId(shellTestid.engineLoading)).toBeTruthy();
    expect(screen.getByTestId(shellTestid.loading).textContent).toBe("Loading…");
    expect(screen.queryByTestId(shellTestid.loadFailed)).toBeNull();
    expect(downloads).toBeGreaterThan(0);
  });

  it("#778 /decks waits in the loading panel, then renders once the module is in", async () => {
    signIn();
    serveAs("active");
    at("/decks");
    render(<App />);

    expect(await screen.findByTestId(shellTestid.engineLoading, undefined, SLOW)).toBeTruthy();
    expectSkeleton(within(screen.getByTestId(shellTestid.engineLoading)).getByTestId(shellTestid.loading), "panel");
    expect(screen.queryByTestId(WORKSHOP)).toBeNull();

    await arrive();

    expect(await screen.findByTestId(WORKSHOP, undefined, SLOW)).toBeTruthy();
    expect(screen.queryByTestId(shellTestid.engineLoading)).toBeNull();
    expect(screen.queryByTestId(shellTestid.loading)).toBeNull();
    expect(window.location.pathname).toBe("/decks");
  });

  it("R2630001 /decks asks for the engine's module while /api/auth/me is still unanswered", async () => {
    signIn();
    vi.stubGlobal(
      "fetch",
      vi.fn((input: unknown) =>
        String(input).endsWith("/api/auth/me")
          ? new Promise<Response>(() => undefined)
          : Promise.resolve(jsonResponse(404, { error: { code: "not_found", message: "no stub" } })),
      ),
    );
    at("/decks");
    render(<App />);

    await waitFor(() => {
      expect(downloads).toBeGreaterThan(0);
    }, SLOW);
    // The gate is still checking the account: the download did not wait for it.
    expect(screen.getByTestId(shellTestid.loading)).toBeTruthy();
    expect(screen.queryByTestId(shellTestid.engineLoading)).toBeNull();
  });

  it("#8852 /daily/:id asks for its game while the engine's module is still loading, and draws that answer", async () => {
    signIn();
    serveAs("active");
    const stubbed = globalThis.fetch;
    const reads = vi.fn();
    const game = {
      expired: true, matchId: "g-1", mode: "random", perMoveDays: 3, seat: "p1", opponent: { profileId: "o-1", username: "Opp#7" },
      portraits: { me: "vanilla", them: "vanilla" }, turn: 12, life: { me: 7, them: 0 }, hasMove: false, theirMove: false, deadline: null,
      over: true, result: { outcome: "win", reason: "concede" }, endedAt: 0, createdAt: 0,
    };
    vi.stubGlobal(
      "fetch",
      vi.fn((input: Request | string | URL, init?: RequestInit) => {
        if (!String(input).endsWith("/api/daily/games/g-1")) return stubbed(input, init);
        reads();
        return Promise.resolve(jsonResponse(200, game));
      }),
    );
    at("/daily/g-1");
    render(<App />);

    expect(await screen.findByTestId(shellTestid.engineLoading, undefined, SLOW)).toBeTruthy();
    expect(reads).toHaveBeenCalledTimes(1);
    await arrive();
    expect(await screen.findByTestId(dailyTestid.expired, undefined, SLOW)).toBeTruthy();
    expect(reads).toHaveBeenCalledTimes(1);
  });

  it("R6058000 /practice asks for its own code while the engine's module is still loading", async () => {
    // `startScreen` reads `routeChunks.practice.load` as it calls it; the lazy screen holds its own
    // reference, so this counts only the early ask.
    const load = vi.spyOn(routeChunks.practice, "load");
    serveAs("active");
    at("/practice");
    render(<App />);

    expect(await screen.findByTestId(shellTestid.engineLoading)).toBeTruthy();
    // The module is not in, and the screen is not drawn, yet its chunk is on its way.
    expect(arrived).toBe(false);
    expect(load).toHaveBeenCalledTimes(1);
  });

  it("R6058000 a failed module's retry asks for the screen's code again, sharing the one import", async () => {
    // The Almanac, not `/practice`: under this file's mock the practice chunk cannot be imported before
    // the module arrives (the real loader, already loaded by the test setup, runs `whenWasmLoaded` at
    // once and meets the mock's throw), so its import is forgotten and asked again, as a failed one is.
    const load = vi.spyOn(routeChunks.almanac, "load");
    serveAs("active");
    at("/almanac");
    render(<App />);
    expect(await screen.findByTestId(shellTestid.engineLoading)).toBeTruthy();
    expect(load).toHaveBeenCalledTimes(1);
    const first = load.mock.results[0]?.value as Promise<unknown>;
    await first;

    await fail();
    fireEvent.click(await screen.findByTestId(shellTestid.retry));

    expect(await screen.findByTestId(shellTestid.engineLoading)).toBeTruthy();
    expect(load).toHaveBeenCalledTimes(2);
    // `routeChunk` keeps one import: the second ask is the first's promise, not a second download.
    expect(load.mock.results[1]?.value).toBe(first);
  });

  it("R2630001 with no session nothing starts: the gate sends the player to sign in", async () => {
    serveAs("active");
    at("/decks");
    render(<App />);

    await waitFor(() => {
      expect(window.location.pathname).toBe("/login");
    }, SLOW);
    expect(downloads).toBe(0);
  });

  it("#778 a module that fails to load shows the error panel, and its retry loads it", async () => {
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    signIn();
    serveAs("active");
    at("/decks");
    render(<App />);
    expect(await screen.findByTestId(shellTestid.engineLoading, undefined, SLOW)).toBeTruthy();
    // The panel can paint before the gate's effect asks `loadWasm()`: a download failed before it
    // asks would hand the gate the next, held one, and the panel would wait forever.
    await waitFor(() => {
      expect(downloads).toBeGreaterThan(0);
    });

    await fail();

    expect(await screen.findByTestId(shellTestid.engineFailed)).toBeTruthy();
    expect(screen.getByTestId(shellTestid.home).getAttribute("href")).toBe("/");
    expect(screen.getByTestId(shellTestid.signOut)).toBeTruthy();

    const before = downloads;
    fireEvent.click(screen.getByTestId(shellTestid.retry));

    expect(await screen.findByTestId(shellTestid.engineLoading)).toBeTruthy();
    expect(downloads).toBeGreaterThan(before);

    await arrive();

    expect(await screen.findByTestId(WORKSHOP, undefined, SLOW)).toBeTruthy();
    await waitFor(() => {
      expect(screen.queryByTestId(shellTestid.engineFailed)).toBeNull();
    });
  });
});
