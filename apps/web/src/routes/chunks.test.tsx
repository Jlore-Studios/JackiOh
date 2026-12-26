// R2116000 (#2116, #2036): a screen's code starts loading on intent toward a control leading there,
// once per route per page load, with the engine for a game's screen. `wasm/index.ts` is mocked as
// `routes/engine-gate.test.tsx` does, so the setup file's real module stays underneath.

import { Suspense, type ReactElement, type ReactNode } from "react";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { clearCosmeticOffersForTests, cosmeticOffersReady, installCosmeticOffers } from "../cards/versions.ts";
import { COSMETIC_OFFERS } from "../wire/generated/cosmeticOffers.ts";

const loadWasm = vi.fn((): Promise<void> => Promise.resolve());
vi.doMock("../wasm/index.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  loadWasm,
}));
const loadSceneData = vi.fn((): Promise<void> => Promise.resolve());
vi.doMock("../cards/art/sceneLoader.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  loadSceneData,
}));
const { resetRoutePrefetchForTests, routeChunk, routeChunks, startScreen, watchRouteIntent } = await import("./chunks.tsx");

function Stub(): ReactElement {
  return <p data-testid="stub-screen">stub</p>;
}
const stubModule = { default: Stub };

let stop: () => void = () => undefined;

beforeEach(() => {
  resetRoutePrefetchForTests();
  loadWasm.mockClear();
  loadSceneData.mockClear();
  stop = watchRouteIntent(document);
});

afterEach(() => {
  stop();
  cleanup();
  Reflect.deleteProperty(navigator, "connection");
  vi.restoreAllMocks();
  vi.unstubAllEnvs();
});

describe("R2116000 prefetching a screen on intent", () => {
  it("R2116000 hovering a control calls its route's import once, and a second hover starts no new fetch", () => {
    const load = vi.spyOn(routeChunks.privacy, "load").mockResolvedValue(stubModule);
    render(
      <a href="/privacy">
        <span>Privacy</span>
      </a>,
    );
    const inner = screen.getByText("Privacy");

    fireEvent.pointerEnter(inner);
    expect(load).toHaveBeenCalledTimes(1);

    fireEvent.pointerEnter(inner);
    fireEvent.focus(inner);
    fireEvent.touchStart(inner);
    expect(load).toHaveBeenCalledTimes(1);
  });

  it("R2116000 focus or a touch on a button that names its route in data-route prefetches that route", () => {
    const terms = vi.spyOn(routeChunks.terms, "load").mockResolvedValue(stubModule);
    const almanac = vi.spyOn(routeChunks.almanac, "load").mockResolvedValue(stubModule);
    render(
      <>
        <button type="button" data-route="/terms">
          Terms
        </button>
        <button type="button" data-route="/almanac?card=c001">
          Almanac
        </button>
      </>,
    );

    fireEvent.focus(screen.getByText("Terms"));
    expect(terms).toHaveBeenCalledTimes(1);

    fireEvent.touchStart(screen.getByText("Almanac"));
    expect(almanac).toHaveBeenCalledTimes(1);
  });

  it("R9231000 a card's address prefetches the Almanac", () => {
    const almanac = vi.spyOn(routeChunks.almanac, "load").mockResolvedValue(stubModule);
    render(<a href="/almanac/core-001">Big D-fender</a>);
    fireEvent.pointerEnter(screen.getByText("Big D-fender"));
    expect(almanac).toHaveBeenCalledTimes(1);
  });

  it("R2116000 a link to another site, or to a screen in the entry chunk, prefetches nothing", () => {
    const loads = Object.values(routeChunks)
      .filter((chunk) => chunk !== null)
      .map((chunk) => vi.spyOn(chunk, "load"));
    render(
      <>
        <a href="https://example.com/privacy">Elsewhere</a>
        <a href="/">Home</a>
      </>,
    );

    fireEvent.pointerEnter(screen.getByText("Elsewhere"));
    fireEvent.pointerEnter(screen.getByText("Home"));

    for (const load of loads) expect(load).not.toHaveBeenCalled();
    expect(loadWasm).not.toHaveBeenCalled();
  });

  it("R2116000 a prefetch and the route's own load share one import, and a failed one is asked again", async () => {
    const importScreen = vi
      .fn<() => Promise<typeof stubModule>>()
      .mockRejectedValueOnce(new Error("flaky network"))
      .mockResolvedValue(stubModule);
    const chunk = routeChunk(importScreen);

    await expect(chunk.load()).rejects.toThrow("flaky network");
    const retry = chunk.load();
    await expect(retry).resolves.toBe(stubModule);
    expect(importScreen).toHaveBeenCalledTimes(2);
  });

  it("R2116000 a prefetched route renders without showing the Suspense fallback", async () => {
    const fallbackSpy = vi.fn();
    function Fallback(): ReactNode {
      fallbackSpy();
      return null;
    }

    const cold = routeChunk(() => Promise.resolve(stubModule));
    render(
      <Suspense fallback={<Fallback />}>
        <cold.Screen />
      </Suspense>,
    );
    await screen.findByTestId("stub-screen");
    expect(fallbackSpy).toHaveBeenCalled();
    cleanup();
    fallbackSpy.mockClear();

    const warm = routeChunk(() => Promise.resolve(stubModule));
    await act(() => warm.load());
    render(
      <Suspense fallback={<Fallback />}>
        <warm.Screen />
      </Suspense>,
    );
    expect(screen.getByTestId("stub-screen")).toBeInTheDocument();
    expect(fallbackSpy).not.toHaveBeenCalled();
  });

  it("R2116000 Save-Data turns all prefetching off", () => {
    Object.defineProperty(navigator, "connection", { value: { saveData: true }, configurable: true });
    const load = vi.spyOn(routeChunks.practice, "load").mockResolvedValue(stubModule);
    render(<a href="/practice">Practice</a>);
    const link = screen.getByText("Practice");

    fireEvent.pointerEnter(link);
    fireEvent.focus(link);
    fireEvent.touchStart(link);

    expect(load).not.toHaveBeenCalled();
    expect(loadWasm).not.toHaveBeenCalled();
  });

  it("R2116000 intent toward Practice starts loadWasm(), and intent toward a page with no game does not", () => {
    const practice = vi.spyOn(routeChunks.practice, "load").mockResolvedValue(stubModule);
    const copyright = vi.spyOn(routeChunks.copyright, "load").mockResolvedValue(stubModule);
    render(
      <>
        <a href="/copyright">Copyright</a>
        <a href="/practice">Practice</a>
      </>,
    );

    fireEvent.pointerEnter(screen.getByText("Copyright"));
    expect(copyright).toHaveBeenCalledTimes(1);
    expect(loadWasm).not.toHaveBeenCalled();

    fireEvent.pointerEnter(screen.getByText("Practice"));
    expect(practice).toHaveBeenCalledTimes(1);
    expect(loadWasm).toHaveBeenCalledTimes(1);
  });

  it("B13 intent toward the Dungeon run and its stats starts their chunks and loadWasm()", () => {
    const dungeon = vi.spyOn(routeChunks.dungeon, "load").mockResolvedValue(stubModule);
    const stats = vi.spyOn(routeChunks.dungeonStats, "load").mockResolvedValue(stubModule);
    render(
      <>
        <a href="/dungeon">Dungeon</a>
        <a href="/dungeon/stats">Dungeon stats</a>
      </>,
    );

    fireEvent.pointerEnter(screen.getByText("Dungeon"));
    expect(dungeon).toHaveBeenCalledTimes(1);
    expect(loadWasm).toHaveBeenCalledTimes(1);

    fireEvent.pointerEnter(screen.getByText("Dungeon stats"));
    expect(stats).toHaveBeenCalledTimes(1);
    expect(loadWasm).toHaveBeenCalledTimes(2);
  });

  it("R2116000 intent toward the catalog screens starts loadWasm() and loadSceneData()", () => {
    const collection = vi.spyOn(routeChunks.collection, "load").mockResolvedValue(stubModule);
    const decks = vi.spyOn(routeChunks.decks, "load").mockResolvedValue(stubModule);
    const almanac = vi.spyOn(routeChunks.almanac, "load").mockResolvedValue(stubModule);
    const stats = vi.spyOn(routeChunks.stats, "load").mockResolvedValue(stubModule);
    const patchNotes = vi.spyOn(routeChunks.patchNotes, "load").mockResolvedValue(stubModule);
    render(
      <>
        <a href="/collection">Collection</a>
        <a href="/decks">Decks</a>
        <a href="/almanac">Almanac</a>
        <a href="/stats">Stats</a>
        <a href="/patch-notes">Patch notes</a>
      </>,
    );

    fireEvent.pointerEnter(screen.getByText("Collection"));
    fireEvent.focus(screen.getByText("Decks"));
    fireEvent.touchStart(screen.getByText("Almanac"));
    fireEvent.pointerEnter(screen.getByText("Stats"));
    fireEvent.pointerEnter(screen.getByText("Patch notes"));

    expect(collection).toHaveBeenCalledTimes(1);
    expect(decks).toHaveBeenCalledTimes(1);
    expect(almanac).toHaveBeenCalledTimes(1);
    expect(stats).toHaveBeenCalledTimes(1);
    expect(patchNotes).toHaveBeenCalledTimes(1);
    expect(loadWasm).toHaveBeenCalledTimes(5);
    expect(loadSceneData).toHaveBeenCalledTimes(5);
  });

  it("#4517 intent toward /account loads its chunk and starts loadWasm() and loadSceneData()", () => {
    const account = vi.spyOn(routeChunks.account, "load").mockResolvedValue(stubModule);
    render(<a href="/account">Account</a>);

    fireEvent.pointerEnter(screen.getByText("Account"));

    expect(account).toHaveBeenCalledTimes(1);
    expect(loadWasm).toHaveBeenCalledTimes(1);
    expect(loadSceneData).toHaveBeenCalledTimes(1);
  });

  it("R2116000 intent toward Together and the leaderboard starts loadWasm() and loadSceneData()", () => {
    const together = vi.spyOn(routeChunks.together, "load").mockResolvedValue(stubModule);
    const leaderboard = vi.spyOn(routeChunks.leaderboard, "load").mockResolvedValue(stubModule);
    render(
      <>
        <a href="/together">Together</a>
        <a href="/leaderboard">Leaderboard</a>
      </>,
    );

    fireEvent.pointerEnter(screen.getByText("Together"));
    fireEvent.focus(screen.getByText("Leaderboard"));

    expect(together).toHaveBeenCalledTimes(1);
    expect(leaderboard).toHaveBeenCalledTimes(1);
    expect(loadWasm).toHaveBeenCalledTimes(2);
    expect(loadSceneData).toHaveBeenCalledTimes(2);
  });

  it("R2116000 intent toward engine-free screens loads only their chunk", () => {
    const privacy = vi.spyOn(routeChunks.privacy, "load").mockResolvedValue(stubModule);
    const terms = vi.spyOn(routeChunks.terms, "load").mockResolvedValue(stubModule);
    const purchases = vi.spyOn(routeChunks.purchases, "load").mockResolvedValue(stubModule);
    const login = vi.spyOn(routeChunks.login, "load").mockResolvedValue(stubModule);
    const copyright = vi.spyOn(routeChunks.copyright, "load").mockResolvedValue(stubModule);
    render(
      <>
        <a href="/privacy">Privacy</a>
        <a href="/terms">Terms</a>
        <a href="/purchases">Purchases</a>
        <a href="/login">Sign in</a>
        <a href="/copyright">Copyright</a>
      </>,
    );

    fireEvent.pointerEnter(screen.getByText("Privacy"));
    fireEvent.focus(screen.getByText("Terms"));
    fireEvent.touchStart(screen.getByText("Purchases"));
    fireEvent.pointerEnter(screen.getByText("Sign in"));
    fireEvent.focus(screen.getByText("Copyright"));

    expect(privacy).toHaveBeenCalledTimes(1);
    expect(terms).toHaveBeenCalledTimes(1);
    expect(purchases).toHaveBeenCalledTimes(1);
    expect(login).toHaveBeenCalledTimes(1);
    expect(copyright).toHaveBeenCalledTimes(1);
    expect(loadWasm).not.toHaveBeenCalled();
    expect(loadSceneData).not.toHaveBeenCalled();
  });

  it("R2116000 a production build has no dev-only route to prefetch", async () => {
    vi.stubEnv("MODE", "production");
    vi.resetModules();
    const production = await import("./chunks.tsx");

    expect(production.routeChunks.hotseat).toBeNull();
    expect(production.routeChunks.duosDev).toBeNull();
    // R2784000: the motif gallery too.
    expect(production.routeChunks.fxGallery).toBeNull();
    // R8355000: the puzzle board too.
    expect(production.routeChunks.puzzleDev).toBeNull();
    // #9260: Battlegrounds too, which stays closed in production.
    expect(production.routeChunks.battlegroundsDev).toBeNull();
    expect(() => production.prefetchRoute("/dev/hotseat")).not.toThrow();
  });
});

describe("R2630001 starting a gated screen", () => {
  it("#4517 startScreen(\"/account\", true) asks for the account chunk beside the engine", () => {
    const account = vi.spyOn(routeChunks.account, "load").mockResolvedValue(stubModule);
    startScreen("/account", true);
    expect(account).toHaveBeenCalledTimes(1);
    expect(loadWasm).toHaveBeenCalledTimes(1);
    expect(loadSceneData).toHaveBeenCalledTimes(1);
  });

  it("#4517 startScreen(\"/privacy\", false) loads only its chunk", () => {
    const privacy = vi.spyOn(routeChunks.privacy, "load").mockResolvedValue(stubModule);
    startScreen("/privacy", false);
    expect(privacy).toHaveBeenCalledTimes(1);
    expect(loadWasm).not.toHaveBeenCalled();
    expect(loadSceneData).not.toHaveBeenCalled();
  });
});

describe("#4714 the shop's chunk", () => {
  it("#4714 arrives with the cosmetic offers its chase choice reads, though the shop draws no gate", async () => {
    clearCosmeticOffersForTests();
    try {
      const shop = await routeChunks.shop.load();
      expect(typeof shop.default).toBe("function");
      expect(cosmeticOffersReady()).toBe(true);
    } finally {
      installCosmeticOffers(COSMETIC_OFFERS);
    }
  });
});
