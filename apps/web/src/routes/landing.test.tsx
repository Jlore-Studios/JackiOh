// B37/B38: `/` renders `LandingRoute`; its CTA links navigate in place and the corner follows the account.
// B39 layout belongs to the Cypress component spec, not jsdom.

import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import type { ReactElement } from "react";

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { GATE_SLOW_NOTICE_SECONDS } from "@jackioh/server-config";
import { landingFanCardTestid, landingTestid } from "../auth/testids.ts";
import { cardDetailChunk, resetCardDetailPrefetchForTests } from "../cards/inspect/cardDetailChunk.ts";
import { LONG_PRESS_MS } from "../cards/inspect/constants.ts";
import { CARD_SETTINGS_DEFAULTS, writeCardSettings } from "../cards/settings.ts";
import {
  CARD_PICKS_SETTINGS_KEY,
  COSMETICS_SETTINGS_KEY,
  resetCosmeticsForTests,
  writeCardFullArt,
  writeCardPick,
  writeCosmetics,
} from "../cards/cosmetics.ts";
import { resetCardPicksSyncForTests } from "../cards/cardPicksSync.ts";
import { isFullArtCard } from "../cards/fullArt.ts";
import { STAMPS_CHANGED_KEY, resetProficiencySyncForTests } from "../cards/proficiencySync.ts";
import { resetProficiencyForTests, writeOwnStamp } from "../cards/stamps.ts";
import { resetOwnedFullArtForTests } from "../cards/ownedFullArt.ts";
import { clearReadCache } from "../net/readCache.ts";
import { INSPECT_DETAIL, INSPECT_HOVER } from "../cards/inspect/testids.ts";
import { formatNumber } from "../i18n/i18n.ts";
import { paths } from "../net/navigate.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import { REDUCED_MOTION_QUERY } from "../settings/motion.ts";
import { setReducedMotion } from "../test/setup.ts";
import { expectSkeleton } from "../test/skeleton.ts";
import { settle } from "../test/settle.ts";
import { seeded } from "../test/random.ts";
import { PLAYER_STATS_KEY, PLAYER_STATS_VERSION, ROTATION_INTERVAL_MS, ROTATION_MIN_GAMES, ROTATION_SWAP_MS } from "../stats/config.ts";
import { dropPlayerStatsCache } from "../stats/store.ts";
import { at, jsonResponse, signIn } from "../test/stubServer.ts";
import { gameBannerTestid } from "./GameBanner.tsx";
import { MenuShell } from "../shell/MenuShell.tsx";
import LandingRoute from "./landing.tsx";
import {
  EVEN,
  corePool,
  shippedPool,
  dealLandingFan,
  favoringFullArt,
  featureWeight,
  fitsTheFan,
  rotateFan,
  type FanFace,
  type RandomSource,
} from "./landingFan.ts";
import { siteFooterTestid } from "./SiteFooter.tsx";
import { devButtonTestid } from "./DevButton.tsx";

const { App } = await import("../main.tsx");

const FAN_CARDS = 5;

/** R1017002: the page's deal and swap below R639's threshold, with full art on (the default). */
const coreDeal = (random: RandomSource): FanFace[] => dealLandingFan(random, corePool(), favoringFullArt(EVEN, true), true);
const coreSwap = (hand: readonly FanFace[], slot: number, random: RandomSource): FanFace[] =>
  rotateFan(hand, slot, random, corePool(), favoringFullArt(EVEN, true), true);

const at0 = (hand: readonly FanFace[]): string => {
  const id = hand[0]?.def.id;
  if (id === undefined) throw new Error("the fan deals four cards");
  return id;
};

/** A stubbed round trip can outrun the 1 s default under load. */
const SLOW = { timeout: 5_000 } as const;

// Stubbed server

type MeAnswer = "active" | "dev" | "unauthorized" | "hang";

function serve(answer: MeAnswer): void {
  vi.stubGlobal(
    "fetch",
    vi.fn((input: unknown) => {
      const url = typeof input === "string" ? input : String((input as URL).href ?? input);
      if (url.endsWith("/api/auth/me")) {
        if (answer === "hang") return new Promise<Response>(() => {});
        if (answer === "unauthorized") {
          return Promise.resolve(
            jsonResponse(401, { error: { code: "unauthorized", message: "sign in first" } }),
          );
        }
        return Promise.resolve(
          jsonResponse(200, {
            profile: { id: "profile-1", status: "active" },
            emailVerified: true,
            currentMatchId: null,
            email: "player@example.test",
            ...(answer === "dev" ? { isDev: true } : {}),
          }),
        );
      }
      if (url.endsWith("/api/quests")) return Promise.resolve(jsonResponse(200, { quests: [], nextDueAt: null }));
      return Promise.resolve(
        jsonResponse(404, { error: { code: "not_found", message: `no stub for ${url}` } }),
      );
    }),
  );
}

/**
 * Swaps the `matchMedia` stub for one answering the reduced-motion query with `reduce` (and every
 * other query with no match). A new stub function drops `game/mediaQuery.ts`'s cached list, so a
 * re-render after the swap reads the fresh answer, as an OS flip mid-session does.
 */
function stubOsReducedMotion(reduce: boolean): void {
  const wanted = REDUCED_MOTION_QUERY.replace(/\s+/g, "");
  vi.stubGlobal(
    "matchMedia",
    (query: string) =>
      ({
        media: query,
        matches: query.replace(/\s+/g, "") === wanted && reduce,
        onchange: null,
        addListener: () => {},
        removeListener: () => {},
        addEventListener: () => {},
        removeEventListener: () => {},
        dispatchEvent: () => false,
      }) as unknown as MediaQueryList,
  );
}

function landing(): HTMLElement {
  return screen.getByTestId(landingTestid.root);
}

async function expectLeadsTo(element: HTMLElement, path: string): Promise<void> {
  const link = element.closest("a");
  if (link !== null && link.hasAttribute("href")) {
    expect(new URL(link.href, window.location.origin).pathname).toBe(path);
    return;
  }
  fireEvent.click(element);
  await waitFor(() => {
    expect(window.location.pathname).toBe(path);
  }, SLOW);
}

beforeEach(() => {
  window.localStorage.clear();
  dropPlayerStatsCache();
  setReducedMotion(false);
  resetCardDetailPrefetchForTests();
  serve("active");
  at("/");
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  setReducedMotion(false);
  Reflect.deleteProperty(navigator, "connection");
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

// B37: route and CTAs

// R1577000, R1578000: the three doors and where each leads.
const CTAS = [
  ["Play", landingTestid.play, paths.play],
  ["Collection", landingTestid.collection, paths.collection],
  ["Shop", landingTestid.shop, paths.shop],
] as const;

describe("B37 the landing route", () => {
  it("B37 / renders LandingRoute through the route table", async () => {
    render(<App />);
    expect(await screen.findByTestId(landingTestid.root, undefined, SLOW)).toBeInTheDocument();
    expect(window.location.pathname).toBe(paths.landing);
  });

  it.each(CTAS)("B37 %s is a real link to its path", (_label, testid, path) => {
    render(<LandingRoute />);
    const cta = within(landing()).getByTestId(testid);
    const link = cta.closest("a");
    expect(link, `${testid} is an <a href>, so middle-click and open-in-new-tab work`).not.toBeNull();
    expect(link?.getAttribute("href")).toBe(path);
  });

  it.each(CTAS)("B37 a plain left click on %s navigates in place", (_label, testid, path) => {
    render(<LandingRoute />);
    const cta = within(landing()).getByTestId(testid);

    const notPrevented = fireEvent.click(cta, { button: 0 });

    expect(window.location.pathname).toBe(path);
    expect(notPrevented).toBe(false);
  });

  it.each([
    ["a ctrl-click", { button: 0, ctrlKey: true }],
    ["a cmd-click", { button: 0, metaKey: true }],
    ["a middle click", { button: 1 }],
  ] as const)("B37 %s is left to the browser: no in-page navigation, default kept", (_name, init) => {
    render(<LandingRoute />);
    for (const [, testid] of CTAS) {
      const cta = within(landing()).getByTestId(testid);
      const notPrevented = fireEvent.click(cta, init);
      expect(notPrevented, `${testid} keeps the browser's default`).toBe(true);
      expect(window.location.pathname).toBe(paths.landing);
    }
  });
});

describe("R9506000 the static home page is the route's first frame", () => {
  it("R9506000 the static home page's doors are the ones a visitor's landing draws", () => {
    const page = new DOMParser().parseFromString(
      readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), "../../index.html"), "utf8"),
      "text/html",
    );
    /** Each door's words, address and look, in order; the dev build's hotseat link is no door. */
    const doors = (root: ParentNode): (string | null)[][] =>
      [...root.querySelectorAll("a.landing-cta")].map((door) => [door.textContent, door.getAttribute("href"), door.className]);
    const { container } = render(<LandingRoute />);
    expect(doors(container)).toHaveLength(3);
    expect(doors(page)).toEqual(doors(container));
    expect(page.querySelector("nav.landing-ctas")?.getAttribute("aria-label")).toBe(
      container.querySelector("nav.landing-ctas")?.getAttribute("aria-label"),
    );
  });
});

describe("R661 the statistics are not a call to action", () => {
  it("R661 the landing page's calls to action carry no Stats link; the site footer's is the only one", () => {
    render(<LandingRoute />);
    const ctas = within(landing()).getByRole("navigation", { name: "Play" });
    expect(within(ctas).queryByText("Stats")).toBeNull();
    expect(ctas.querySelector('a[href="/stats"]')).toBeNull();
    const statsLinks = landing().querySelectorAll('a[href="/stats"]');
    expect(statsLinks).toHaveLength(1);
    expect(statsLinks[0]).toHaveAttribute("data-testid", siteFooterTestid.stats);
  });
});

describe("B37 the corner slot", () => {
  it("B37 anonymous: shows landing-sign-in, which leads to /login, and no landing-account", async () => {
    render(<LandingRoute />);

    const signIn = await screen.findByTestId(landingTestid.signIn, undefined, SLOW);
    expect(screen.queryByTestId(landingTestid.account)).toBeNull();
    expect(landing()).toHaveAttribute("data-account", "anonymous");
    // #3189: the corner link wears the top bar's pill, the one BackLink's Back wears (routes/top-bar.css).
    expect(signIn).toHaveClass("top-bar-button", "top-bar-button--text");
    await expectLeadsTo(signIn, paths.login);
  });

  it("B37 signed in: shows landing-account, which leads to /account, and no landing-sign-in", async () => {
    signIn();
    render(<LandingRoute />);

    const account = await screen.findByTestId(landingTestid.account, undefined, SLOW);
    expect(screen.queryByTestId(landingTestid.signIn)).toBeNull();
    expect(landing()).toHaveAttribute("data-account", "signed-in");
    expect(account).toHaveClass("top-bar-button", "top-bar-button--text");
    await expectLeadsTo(account, paths.account);
  });

  it("R7362000 Account is compact: the account's glyph, hidden from the reader, and its word as the link's name", async () => {
    signIn();
    render(<LandingRoute />);

    const account = await screen.findByTestId(landingTestid.account, undefined, SLOW);
    expect(account).toHaveClass("top-bar-button--compact");
    expect(account.querySelector("svg.top-bar-button__glyph[aria-hidden='true']")).not.toBeNull();
    expect(account.querySelector(".top-bar-button__word")?.textContent).toBe("Account");
    expect(screen.getByRole("link", { name: "Account" })).toBe(account);
  });

  it("R3156000 R7327000 a dev account gets the shell's one Dev button, before Account", async () => {
    serve("dev");
    signIn();
    render(
      <MenuShell path={paths.landing}>
        <LandingRoute />
      </MenuShell>,
    );
    const account = await screen.findByTestId(landingTestid.account, undefined, SLOW);
    const button = await screen.findByTestId(devButtonTestid.button, undefined, SLOW);
    expect(button).toHaveTextContent("Dev");
    expect(screen.getAllByTestId(devButtonTestid.button)).toHaveLength(1);
    expect(button.nextElementSibling).toBe(account);
  });

  it("R3156000 a player the server does not call a dev account gets no Dev button", async () => {
    signIn();
    render(
      <MenuShell path={paths.landing}>
        <LandingRoute />
      </MenuShell>,
    );
    await screen.findByTestId(landingTestid.account, undefined, SLOW);
    expect(screen.queryByTestId(devButtonTestid.button)).toBeNull();
  });

  it("R7482000 while /api/auth/me is unanswered the slot holds Account's skeleton, its words a status line, until the slow notice offers Account", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    signIn();
    serve("hang");
    render(<LandingRoute />);

    expect(landing()).toHaveAttribute("data-account", "loading");
    const status = screen.getByTestId(landingTestid.accountLoading);
    expect(status).toHaveTextContent("Checking your account…");
    expectSkeleton(status, "control");
    const skeleton = status.closest(".skeleton");
    expect(skeleton?.parentElement).toHaveClass("landing-corner");
    expect(skeleton?.querySelector(".skeleton__control > .skeleton__word")).toHaveTextContent("Account");
    await act(async () => {
      await vi.advanceTimersByTimeAsync(GATE_SLOW_NOTICE_SECONDS * 1000 - 1);
    });
    expect(screen.queryByTestId(landingTestid.signIn)).toBeNull();
    expect(screen.queryByTestId(landingTestid.account)).toBeNull();
    expect(screen.getByTestId(landingTestid.accountLoading)).toBeInTheDocument();
    expect(landing()).toHaveAttribute("data-account", "loading");
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1);
    });
    expect(screen.getByTestId(landingTestid.account)).toBeInTheDocument();
    expect(screen.queryByTestId(landingTestid.accountLoading)).toBeNull();
  });

  it("R7482000 the answer puts Account where its skeleton stood, first in the corner", async () => {
    signIn();
    render(<LandingRoute />);
    const corner = landing().querySelector(".landing-corner");
    const skeleton = screen.getByTestId(landingTestid.accountLoading).closest(".skeleton");
    expect(corner?.firstElementChild).toBe(skeleton);

    const account = await screen.findByTestId(landingTestid.account, undefined, SLOW);
    expect(corner?.firstElementChild).toBe(account);
    expect(screen.queryByTestId(landingTestid.accountLoading)).toBeNull();
  });

  it("B37 a token the server refuses is anonymous: the slot offers landing-sign-in", async () => {
    signIn();
    serve("unauthorized");
    render(<LandingRoute />);

    expect(await screen.findByTestId(landingTestid.signIn, undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByTestId(landingTestid.account)).toBeNull();
    await waitFor(() => {
      expect(landing()).toHaveAttribute("data-account", "anonymous");
    }, SLOW);
    expect(window.location.pathname).toBe(paths.landing);
  });

  it("B37 a device that holds a session is offered landing-account, not sign-in, when /api/auth/me cannot be reached", async () => {
    signIn();
    vi.stubGlobal("fetch", vi.fn(() => Promise.reject(new TypeError("Failed to fetch"))));
    render(<LandingRoute />);

    await waitFor(() => {
      expect(landing()).toHaveAttribute("data-account", "signed-in");
    }, SLOW);
    expect(screen.getByTestId(landingTestid.account)).toBeInTheDocument();
    expect(screen.queryByTestId(landingTestid.signIn)).toBeNull();
  });

  it("B37 a device with no session is offered sign-in when /api/auth/me cannot be reached", async () => {
    vi.stubGlobal("fetch", vi.fn(() => Promise.reject(new TypeError("Failed to fetch"))));
    render(<LandingRoute />);

    expect(await screen.findByTestId(landingTestid.signIn, undefined, SLOW)).toBeInTheDocument();
    expect(landing()).toHaveAttribute("data-account", "anonymous");
  });

  it("B37 the three doors are there whatever the slot shows", async () => {
    signIn();
    serve("hang");
    render(<LandingRoute />);
    for (const [, testid] of CTAS) expect(within(landing()).getByTestId(testid)).toBeInTheDocument();
  });

  it("R1578000 the Play door leads to the hub, where online play comes first", () => {
    render(<LandingRoute />);
    const ctas = within(landing()).getByRole("navigation", { name: "Play" });
    const play = within(ctas).getByTestId(landingTestid.play);
    expect(play.closest("a")?.getAttribute("href")).toBe(paths.play);
    expect(paths.play).toBe("/play");
    // The hub, not the landing, takes the account promise back: nothing here says none is needed.
    expect(within(ctas).queryByText(/No account needed/)).toBeNull();
  });

  it("R1577000 the removed entries have no call to action on the landing", () => {
    render(<LandingRoute />);
    const ctas = within(landing()).getByRole("navigation", { name: "Play" });
    for (const path of [paths.together, paths.decks]) {
      expect(ctas.querySelector(`a[href="${path}"]`), `${path} has no door`).toBeNull();
    }
    // Nothing beside the doors asks for more than an account.
    expect(within(ctas).queryByText(/invite code/)).toBeNull();
  });

  it("R1577000 Play reads as the main action: it is the primary door, largest and first", () => {
    render(<LandingRoute />);
    const ctas = within(landing()).getByRole("navigation", { name: "Play" });
    // The dev-only hotseat link shares the nav but is no door.
    const doors = [...ctas.querySelectorAll("a.landing-cta")];
    expect(doors.map((door) => door.getAttribute("data-testid"))).toEqual([
      landingTestid.play,
      landingTestid.collection,
      landingTestid.shop,
    ]);
    expect(doors[0]).toHaveClass("landing-cta--primary");
  });
});

// B38: hero
// R374: a seeded source must yield the same fan hand.

describe("B38 the hero", () => {
  it("B38 shows the JackiOh wordmark", () => {
    render(<LandingRoute />);
    const wordmarks = within(landing()).queryAllByText(
      (_content, element) => element !== null && (element.textContent ?? "").replace(/\s+/g, "") === "JackiOh",
    );
    expect(wordmarks.length).toBeGreaterThan(0);
  });

  it("B38 R639 the fan holds exactly five cards, landing-fan-card-0 to -4: four faces that are buttons, and a back hidden from assistive tech", () => {
    render(<LandingRoute />);
    const fan = within(landing()).getByTestId(landingTestid.fan);

    for (let index = 0; index < FAN_CARDS - 1; index += 1) {
      const card = within(fan).getByTestId(landingFanCardTestid(index));
      expect(card, `${landingFanCardTestid(index)} is a button`).toHaveAttribute("role", "button");
      expect(card.getAttribute("aria-label")).toMatch(/^Read /);
      expect(card.closest('[aria-hidden="true"]'), `${landingFanCardTestid(index)} is readable`).toBeNull();
    }
    const back = within(fan).getByTestId(landingFanCardTestid(FAN_CARDS - 1));
    expect(back.closest('[aria-hidden="true"]'), "the card back is aria-hidden").not.toBeNull();
    expect(screen.queryByTestId(landingFanCardTestid(FAN_CARDS))).toBeNull();
  });

  it("B38 R374 the fan's cards are the game's own faces, named and costed, with a card back last (integration QA)", () => {
    render(<LandingRoute random={seeded(38)} />);
    const fan = within(landing()).getByTestId(landingTestid.fan);
    const faces = [0, 1, 2, 3].map((index) => within(fan).getByTestId(landingFanCardTestid(index)));
    const hand = coreDeal(seeded(38));

    for (const [index, face] of faces.entries()) {
      const { def, radiant } = hand[index] ?? { def: undefined, radiant: false };
      expect(face.querySelector(".cf"), `fan card ${String(index)} is a CardFace`).not.toBeNull();
      expect(face).toHaveAttribute("data-def-id", def?.id);
      expect(face.querySelector(".card-name")?.textContent).toBe(def?.name);
      expect(face.querySelector(".cost-gem")?.textContent).toBe(String(def?.cost));
      expect(face.getAttribute("data-radiant") === "true").toBe(radiant);
    }
    const back = within(fan).getByTestId(landingFanCardTestid(4));
    expect(back).toHaveAttribute("data-face", "down");
    expect(back.querySelector(".cf-back")).not.toBeNull();
    expect(back.textContent).toBe("");
  });

  it("R374 each visit deals its own hand, and a re-render in the same visit does not deal again", () => {
    const shown = (): string[] =>
      [0, 1, 2, 3].map((index) => screen.getByTestId(landingFanCardTestid(index)).getAttribute("data-def-id") ?? "");
    const first = render(<LandingRoute random={seeded(1)} />);
    const hand = shown();
    expect(hand).toEqual(coreDeal(seeded(1)).map(({ def }) => def.id));
    first.rerender(<LandingRoute random={seeded(2)} />);
    expect(shown()).toEqual(hand);
    first.unmount();
    render(<LandingRoute random={seeded(2)} />);
    expect(shown()).toEqual(coreDeal(seeded(2)).map(({ def }) => def.id));
    expect(shown()).not.toEqual(hand);
  });

  it("B38 the corner holds the settings gear beside Sign in, as every other screen's top bar does", () => {
    render(<LandingRoute />);
    const gear = within(landing()).getByTestId("settings-open-nav");
    expect(gear.closest(".landing-corner")).not.toBeNull();
    expect(gear).toHaveAttribute("aria-label", "Settings");
    fireEvent.click(gear);
    expect(screen.getByTestId("settings-panel")).toBeInTheDocument();
  });

  it("B38 data-motion is full when reduced motion is not requested", () => {
    render(<LandingRoute />);
    expect(landing()).toHaveAttribute("data-motion", "full");
  });

  it("B38 data-motion is reduced under prefers-reduced-motion", () => {
    setReducedMotion(true);
    render(<LandingRoute />);
    expect(landing()).toHaveAttribute("data-motion", "reduced");
  });

  it("B38 data-motion is reduced under the settings panel's Reduce motion, live", () => {
    render(<LandingRoute />);
    expect(landing()).toHaveAttribute("data-motion", "full");
    try {
      act(() => {
        writeSettings({ reduceMotion: true });
      });
      expect(landing()).toHaveAttribute("data-motion", "reduced");
      expect(document.documentElement).toHaveAttribute("data-reduce-motion", "true");
    } finally {
      act(() => {
        writeSettings({ reduceMotion: false });
      });
      __resetSettingsForTests();
    }
    expect(landing()).toHaveAttribute("data-motion", "full");
  });

  it("B38 the OS setting flips the landing mid-session", () => {
    const view = render(<LandingRoute />);
    expect(landing()).toHaveAttribute("data-motion", "full");
    try {
      stubOsReducedMotion(true);
      view.rerender(<LandingRoute />);
      expect(landing()).toHaveAttribute("data-motion", "reduced");
      stubOsReducedMotion(false);
      view.rerender(<LandingRoute />);
      expect(landing()).toHaveAttribute("data-motion", "full");
    } finally {
      vi.unstubAllGlobals();
    }
  });
});

// R639/R704: fan rotation, full-size detail, statistics, and below-threshold Core-card swaps.

function withGames(games: number, cards: Record<string, Record<string, number>> = {}): void {
  window.localStorage.setItem(
    PLAYER_STATS_KEY,
    JSON.stringify({ v: PLAYER_STATS_VERSION, games, wins: games, losses: 0, draws: 0, cards }),
  );
  dropPlayerStatsCache();
}

function shownIds(): string[] {
  return [0, 1, 2, 3].map((index) => screen.getByTestId(landingFanCardTestid(index)).getAttribute("data-def-id") ?? "");
}

describe("R639 the homescreen rotation", () => {
  afterEach(() => {
    vi.useRealTimers();
    dropPlayerStatsCache();
  });

  it("R704 below the threshold the fan deals Core and swaps one slot a step, left to right", () => {
    vi.useFakeTimers();
    withGames(ROTATION_MIN_GAMES - 1);
    render(<LandingRoute random={seeded(5)} />);

    const mirror = seeded(5);
    let expected = coreDeal(mirror);
    expect(shownIds()).toEqual(expected.map(({ def }) => def.id));

    for (const slot of [0, 1, 2, 3, 0]) {
      const before = shownIds();
      act(() => {
        vi.advanceTimersByTime(ROTATION_INTERVAL_MS);
      });
      expected = coreSwap(expected, slot, mirror);
      const after = shownIds();
      expect(after).toEqual(expected.map(({ def }) => def.id));
      expect(after.filter((id, at) => id !== before[at])).toHaveLength(1);
      expect(after[slot]).not.toBe(before[slot]);
      expect(new Set(after).size).toBe(after.length);
    }
  });

  it("R704 a swap fizzles the card going out over the new one, then lets it go", () => {
    vi.useFakeTimers();
    withGames(0);
    render(<LandingRoute random={seeded(5)} />);
    expect(screen.queryByTestId(landingTestid.fanLeaving)).toBeNull();
    const before = shownIds();
    act(() => {
      vi.advanceTimersByTime(ROTATION_INTERVAL_MS);
    });
    const ghost = screen.getByTestId(landingTestid.fanLeaving);
    expect(ghost).toHaveAttribute("data-def-id", before[0]);
    expect(ghost).toHaveAttribute("aria-hidden", "true");
    expect(ghost.getAttribute("role")).toBeNull();
    expect(ghost.getAttribute("data-testid")).not.toMatch(/^landing-fan-card-/);
    act(() => {
      vi.advanceTimersByTime(ROTATION_SWAP_MS);
    });
    expect(screen.queryByTestId(landingTestid.fanLeaving)).toBeNull();
  });

  it("R704 the deal plays no apparition, while a swapped card gathers out of the fizzle's smoke", () => {
    vi.useFakeTimers();
    withGames(0);
    render(<LandingRoute random={seeded(5)} />);
    for (const index of [0, 1, 2, 3]) {
      expect(screen.getByTestId(landingFanCardTestid(index))).toHaveAttribute("data-entry", "deal");
    }
    act(() => {
      vi.advanceTimersByTime(ROTATION_INTERVAL_MS);
    });
    expect(screen.getByTestId(landingFanCardTestid(0))).toHaveAttribute("data-entry", "swap");
    for (const index of [1, 2, 3]) {
      expect(screen.getByTestId(landingFanCardTestid(index))).toHaveAttribute("data-entry", "deal");
    }
    act(() => {
      vi.advanceTimersByTime(ROTATION_SWAP_MS);
    });
    expect(screen.queryByTestId(landingTestid.fanLeaving)).toBeNull();
    expect(screen.getByTestId(landingFanCardTestid(0))).toHaveAttribute("data-entry", "swap");
  });

  it("R704 the fan carries the swap's length for the sheet, whose fizzle and apparition borrow the board's refused-card look", () => {
    render(<LandingRoute random={seeded(5)} />);
    const fan = screen.getByTestId(landingTestid.fan);
    expect(fan.style.getPropertyValue("--fan-swap")).toBe(`${String(ROTATION_SWAP_MS)}ms`);
    const sheet = readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), "landing.css"), "utf8");
    expect(sheet).toContain(".landing .landing-fan-card--leaving {");
    expect(sheet).toContain('.landing .landing-fan-card[data-entry="swap"] {');
    expect(sheet).toContain("@keyframes landing-fizzle");
    expect(sheet).toContain("@keyframes landing-apparition");
  });

  it("R639 at the threshold the fan deals from every set and swaps one slot a step, left to right", () => {
    vi.useFakeTimers();
    withGames(ROTATION_MIN_GAMES);
    render(<LandingRoute random={seeded(5)} />);

    const mirror = seeded(5);
    let expected = dealLandingFan(mirror, shippedPool(), favoringFullArt(featureWeight, true), true);
    expect(shownIds()).toEqual(expected.map(({ def }) => def.id));

    for (const slot of [0, 1, 2, 3, 0]) {
      const before = shownIds();
      act(() => {
        vi.advanceTimersByTime(ROTATION_INTERVAL_MS);
      });
      expected = rotateFan(expected, slot, mirror, shippedPool(), favoringFullArt(featureWeight, true), true);
      const after = shownIds();
      expect(after).toEqual(expected.map(({ def }) => def.id));
      expect(after.filter((id, at) => id !== before[at])).toHaveLength(1);
      expect(after[slot]).not.toBe(before[slot]);
      expect(new Set(after).size).toBe(after.length);
    }
  });

  it("R639 across a long visit the fan shows cards of Classic and Classic+ as well as Core", () => {
    vi.useFakeTimers();
    withGames(ROTATION_MIN_GAMES + 40);
    render(<LandingRoute random={seeded(11)} />);
    const sets = new Set<string>();
    const poolById = new Map(shippedPool().map((def) => [def.id, def]));
    for (let step = 0; step < 60; step += 1) {
      for (const id of shownIds()) sets.add(poolById.get(id)?.set ?? "?");
      act(() => {
        vi.advanceTimersByTime(ROTATION_INTERVAL_MS);
      });
    }
    expect(sets.has("Core")).toBe(true);
    expect(sets.has("Classic")).toBe(true);
    expect(sets.has("Classic+")).toBe(true);
    expect(sets.has("?")).toBe(false);
  });

  // One visit a test: the three in one ran past vitest's 5 s default on a loaded runner.
  for (const [games, setting] of [
    [0, "on"],
    [ROTATION_MIN_GAMES, "on"],
    [ROTATION_MIN_GAMES, "off"],
  ] as const) {
    it(`R1017002 across a long visit the fan deals and swaps only cards that print whole on a fan card (${games} games, full art ${setting})`, () => {
      const fullArt = setting === "on";
      vi.useFakeTimers();
      withGames(games);
      writeCardSettings({ fullArt });
      const view = render(<LandingRoute random={seeded(17)} />);
      const byId = new Map(shippedPool().map((def) => [def.id, def]));
      for (let step = 0; step < 40; step += 1) {
        for (const id of shownIds()) {
          const def = byId.get(id);
          expect(def, id).toBeDefined();
          if (def !== undefined) expect(fitsTheFan(def, fullArt), `${id} with full art ${setting}`).toBe(true);
        }
        act(() => {
          vi.advanceTimersByTime(ROTATION_INTERVAL_MS);
        });
      }
      view.unmount();
      dropPlayerStatsCache();
      writeCardSettings({ ...CARD_SETTINGS_DEFAULTS });
    });
  }

  it("R639 the hand holds still under reduced motion, while a pointer or focus is on it, and while a card is open", async () => {
    vi.useFakeTimers();
    withGames(ROTATION_MIN_GAMES);
    setReducedMotion(true);
    const reduced = render(<LandingRoute random={seeded(5)} />);
    const dealt = shownIds();
    act(() => {
      vi.advanceTimersByTime(ROTATION_INTERVAL_MS * 3);
    });
    expect(shownIds()).toEqual(dealt);
    reduced.unmount();

    setReducedMotion(false);
    render(<LandingRoute random={seeded(5)} />);
    const fan = screen.getByTestId(landingTestid.fan);
    fireEvent.mouseEnter(fan);
    act(() => {
      vi.advanceTimersByTime(ROTATION_INTERVAL_MS * 3);
    });
    expect(shownIds()).toEqual(dealt);
    fireEvent.mouseLeave(fan);
    expect(shownIds()).toEqual(dealt);
    act(() => {
      vi.advanceTimersByTime(ROTATION_INTERVAL_MS - 1);
    });
    expect(shownIds()).toEqual(dealt);
    act(() => {
      vi.advanceTimersByTime(1);
    });
    expect(shownIds()).not.toEqual(dealt);
  });

  it("R639 focus moving from one fan card to the next swaps nothing, however long the first was held", () => {
    vi.useFakeTimers();
    withGames(ROTATION_MIN_GAMES);
    render(<LandingRoute random={seeded(5)} />);
    const dealt = shownIds();
    const first = screen.getByTestId(landingFanCardTestid(0));
    fireEvent.focus(first);
    act(() => {
      vi.advanceTimersByTime(ROTATION_INTERVAL_MS * 2);
    });
    fireEvent.blur(first);
    fireEvent.focus(screen.getByTestId(landingFanCardTestid(1)));
    expect(shownIds()).toEqual(dealt);
    act(() => {
      vi.advanceTimersByTime(ROTATION_INTERVAL_MS * 2);
    });
    expect(shownIds()).toEqual(dealt);
  });

  it("R639 a tick still queued when the fan is held swaps nothing", () => {
    vi.useFakeTimers();
    withGames(ROTATION_MIN_GAMES);
    render(<LandingRoute random={seeded(5)} />);
    const dealt = shownIds();
    // One act, so the tick and the hold reach the page in one render.
    act(() => {
      vi.advanceTimersByTime(ROTATION_INTERVAL_MS);
      fireEvent.mouseEnter(screen.getByTestId(landingTestid.fan));
    });
    expect(shownIds()).toEqual(dealt);
  });
});

describe("R639 a fan card opens at full size", () => {
  it("R639 a click opens the card's detail dialog and Close puts it away", async () => {
    render(<LandingRoute random={seeded(3)} />);
    const face = screen.getByTestId(landingFanCardTestid(1));
    expect(screen.queryByTestId(INSPECT_DETAIL)).toBeNull();
    fireEvent.click(face);
    const detail = await screen.findByTestId(INSPECT_DETAIL, undefined, SLOW);
    expect(detail.textContent).toContain(face.querySelector(".card-name")?.textContent ?? "(no name)");
    fireEvent.keyDown(detail, { key: "Escape" });
    await waitFor(() => {
      expect(screen.queryByTestId(INSPECT_DETAIL)).toBeNull();
    });
  });

  it("R639 Enter and Space on a focused face open it too, for a keyboard or a screen reader", async () => {
    render(<LandingRoute random={seeded(3)} />);
    const face = screen.getByTestId(landingFanCardTestid(0));
    fireEvent.keyDown(face, { key: "Tab" });
    expect(screen.queryByTestId(INSPECT_DETAIL)).toBeNull();
    fireEvent.keyDown(face, { key: "Enter" });
    expect(await screen.findByTestId(INSPECT_DETAIL, undefined, SLOW)).toBeInTheDocument();
  });

  it("R639 pointer, touch or focus intent on a fan card starts the dialog's chunk once, never while saving data", () => {
    // A pass-through spy: stubbing the import would poison the chunk's cache for later tests.
    const load = vi.spyOn(cardDetailChunk, "load");
    render(<LandingRoute random={seeded(3)} />);
    const face = screen.getByTestId(landingFanCardTestid(0));
    fireEvent.pointerEnter(face);
    fireEvent.focus(face);
    fireEvent.touchStart(face);
    expect(load).toHaveBeenCalledTimes(1);

    resetCardDetailPrefetchForTests();
    load.mockClear();
    Object.defineProperty(navigator, "connection", { value: { saveData: true }, configurable: true });
    fireEvent.pointerEnter(face);
    fireEvent.focus(face);
    fireEvent.touchStart(face);
    expect(load).not.toHaveBeenCalled();
  });
});

describe("#165 a touch hold on a fan card", () => {
  it("#165 shows the card's preview while the finger is down, and the release click opens no detail", async () => {
    vi.useFakeTimers();
    try {
      render(<LandingRoute random={seeded(3)} />);
      const face = screen.getByTestId(landingFanCardTestid(1));
      fireEvent.pointerDown(face, { pointerType: "touch", pointerId: 1, isPrimary: true, button: 0 });
      act(() => {
        vi.advanceTimersByTime(LONG_PRESS_MS - 1);
      });
      expect(screen.queryByTestId(INSPECT_HOVER)).toBeNull();
      act(() => {
        vi.advanceTimersByTime(1);
      });
      expect(screen.getByTestId(INSPECT_HOVER).textContent).toContain(face.querySelector(".card-name")?.textContent ?? "(no name)");
      fireEvent.pointerUp(face, { pointerType: "touch", pointerId: 1 });
      expect(screen.queryByTestId(INSPECT_HOVER)).toBeNull();

      fireEvent.click(face);
      await act(async () => {
        await vi.dynamicImportSettled();
      });
      expect(screen.queryByTestId(INSPECT_DETAIL)).toBeNull();
      fireEvent.click(face);
      await act(async () => {
        await vi.dynamicImportSettled();
      });
      expect(screen.getByTestId(INSPECT_DETAIL)).toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("R639 your table", () => {
  it("R639 draws nothing before the first logged game", () => {
    render(<LandingRoute />);
    expect(screen.queryByTestId(landingTestid.stats)).toBeNull();
  });

  it("R639 R1584000 R1743000 the floor shows the device's stats one at a time in a random order, a click moving on", async () => {
    withGames(4, { "core-004": { seen: 4, played: 9, playedInWin: 4 } });
    render(<LandingRoute random={seeded(5)} />);
    await act(async () => {
      await vi.dynamicImportSettled();
    });
    const table = screen.getByTestId(landingTestid.stats);
    const lines: Record<string, string> = {
      "Old faithful": "played 9×",
      Unbreakable: "played 9×, never destroyed",
      "The record": "4 games: 4 won, 0 lost (100% won)",
      "Familiar face": "in 4 of your 4 games",
      Explorer: "1 different card played",
      Collector: `seen 1 of ${formatNumber(shippedPool().length)} cards`,
    };
    const titles = (): string => screen.getByTestId(landingTestid.showcaseTitle).textContent ?? "";
    const seen: string[] = [];
    for (let i = 0; i < Object.keys(lines).length; i += 1) {
      if (i > 0) fireEvent.click(screen.getByTestId(landingTestid.showcase));
      seen.push(titles());
      expect(screen.getByTestId(landingTestid.showcaseLine).textContent).toBe(lines[titles()]);
      expect(table.querySelector('[data-def-id="core-004"]')).not.toBeNull();
    }
    // Five clicks showed six different stats: each of them once, none repeated before all were shown.
    expect([...seen].sort()).toEqual(Object.keys(lines).sort());
    expect(table.querySelector("button[data-testid^='landing-showcase']")).toBeNull();
  });

  it("R2000000 the floor has no note and no Clear", async () => {
    withGames(4, { "core-004": { seen: 4, played: 9 } });
    render(<LandingRoute random={seeded(5)} />);
    await act(async () => {
      await vi.dynamicImportSettled();
    });
    const table = screen.getByTestId(landingTestid.stats);
    expect(table.querySelector(".landing-stats-note")).toBeNull();
    expect(within(table).queryByRole("button", { name: "Clear" })).toBeNull();
    expect(table).not.toHaveTextContent(/this device/u);
  });

  it("R1584000 the record alone shows while the device holds no card to show", () => {
    withGames(4);
    render(<LandingRoute />);
    const table = screen.getByTestId(landingTestid.stats);
    expect(table.textContent).toContain("4 games: 4 won, 0 lost (100% won)");
    expect(screen.queryByTestId(landingTestid.showcase)).toBeNull();
  });

  it("R1584000 the floor holds the stats and the footer, and fills one screen only with stats", () => {
    withGames(4, { "core-004": { played: 9 } });
    render(<LandingRoute />);
    const floor = document.querySelector(".landing-floor");
    expect(floor).not.toBeNull();
    expect(floor?.querySelector('[data-testid="landing-stats"]')).not.toBeNull();
    expect(floor?.querySelector(".site-footer")).not.toBeNull();
    cleanup();
    withGames(0);
    render(<LandingRoute />);
    expect(document.querySelector(".landing-floor > .site-footer")).not.toBeNull();
    expect(document.querySelector(".landing-floor > .landing-stats")).toBeNull();

    const sheet = readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), "landing.css"), "utf8");
    expect(sheet).toContain(".landing .landing-floor:has(> .landing-stats) {");
    // R3728000: one screen inside the menus' shell is the window less its tab bar and insets.
    expect(sheet).toContain("height: var(--shell-screen-h, 100dvh);");
  });
});

// R765: rejoin a live online game from the main menu
describe("R765 the main menu's live-game banner", () => {
  function serveInGame(
    currentMatchId: string | null,
    currentSeriesId: string | null = null,
    currentDuosMatchId: string | null = null,
  ): void {
    vi.stubGlobal(
      "fetch",
      vi.fn((input: unknown) => {
        const url = typeof input === "string" ? input : String((input as URL).href ?? input);
        if (url.endsWith("/api/auth/me")) {
          return Promise.resolve(
            jsonResponse(200, {
              profile: { id: "profile-1", status: "active" },
              emailVerified: true,
              currentMatchId,
              currentSeriesId,
              currentDuosMatchId,
              email: "player@example.test",
            }),
          );
        }
        return Promise.resolve(jsonResponse(404, { error: { code: "not_found", message: `no stub for ${url}` } }));
      }),
    );
  }

  /** R3728002: Home draws the menus' shell's status row, as main.tsx mounts it. */
  function Home(): ReactElement {
    return (
      <MenuShell path={paths.landing}>
        <LandingRoute />
      </MenuShell>
    );
  }

  it("R765 a signed-in player whose match is live sees the banner on top, and Rejoin is a link to the board", async () => {
    signIn();
    serveInGame("m-3");
    render(<Home />);

    const banner = await screen.findByTestId(gameBannerTestid.live, undefined, SLOW);
    expect(banner).toHaveAttribute("data-kind", "match");
    expect(banner).toHaveTextContent("You're in a game");
    const rejoin = within(banner).getByTestId(gameBannerTestid.rejoin);
    const title = screen.getByRole("heading", { level: 1, name: "JackiOh" });
    expect(banner.compareDocumentPosition(title) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    await expectLeadsTo(rejoin, paths.match("m-3"));
  });

  it("R765 between the games of a Conquest series it rejoins the series screen", async () => {
    signIn();
    serveInGame(null, "s-3");
    render(<Home />);
    const rejoin = await screen.findByTestId(gameBannerTestid.rejoin, undefined, SLOW);
    expect(rejoin).toHaveAttribute("href", paths.series("s-3"));
  });

  it("R1566000 a player whose co-op game is live sees the banner, and Rejoin leads to /duos/<id>", async () => {
    signIn();
    serveInGame(null, null, "d-3");
    render(<Home />);

    const banner = await screen.findByTestId(gameBannerTestid.live, undefined, SLOW);
    expect(banner).toHaveAttribute("data-kind", "duos");
    await expectLeadsTo(within(banner).getByTestId(gameBannerTestid.rejoin), paths.duos("d-3"));
  });

  it("R765 no live game, or no account, shows no banner", async () => {
    signIn();
    serveInGame(null);
    render(<Home />);
    await screen.findByTestId(landingTestid.account, undefined, SLOW);
    expect(screen.queryByTestId(gameBannerTestid.live)).toBeNull();
    cleanup();

    window.localStorage.clear();
    serveInGame("m-3");
    render(<Home />);
    await screen.findByTestId(landingTestid.signIn, undefined, SLOW);
    expect(screen.queryByTestId(gameBannerTestid.live)).toBeNull();
  });
});

// R9367000: the home page draws none of the static page's words about the game, to anyone.

/** Fragments of the static page's text (`landingAbout.ts`); `textContent` holds a hidden copy's too. */
const STATIC_WORDS = ["is a 1v1 card game", "How it plays", "Ways to play", "-card deck", "The cards come in", "Play the AI in your browser"] as const;

describe("R9367000 the home page draws no text about the game", () => {
  it("R9367000 the home page draws no text about the game: signed out, signed in, while the account loads", async () => {
    const none = (state: string): void => {
      const page = landing();
      for (const words of STATIC_WORDS) expect(page.textContent, `${state}: ${words}`).not.toContain(words);
      expect(page.querySelector(`a[href="${paths.practice}"]`), `${state}: Practice`).toBeNull();
      expect(page.querySelector(`a[href="${paths.tutorial}"]`), `${state}: Tutorial`).toBeNull();
      expect(page.querySelectorAll(`a[href="${paths.almanac}"]`), `${state}: Almanac`).toHaveLength(1);
      expect(page.querySelectorAll(`a[href="${paths.patchNotes}"]`), `${state}: Patch notes`).toHaveLength(1);
      expect(page.querySelector(".landing-hero")?.nextElementSibling, `${state}: below the hero`).toHaveClass("landing-floor");
    };

    render(<LandingRoute />);
    await waitFor(() => {
      expect(landing()).toHaveAttribute("data-account", "anonymous");
    }, SLOW);
    none("signed out");
    cleanup();

    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    signIn();
    serve("hang");
    render(<LandingRoute />);
    expect(landing()).toHaveAttribute("data-account", "loading");
    none("loading");
    await act(async () => {
      await vi.advanceTimersByTimeAsync(GATE_SLOW_NOTICE_SECONDS * 1000);
    });
    expect(screen.getByTestId(landingTestid.account)).toBeInTheDocument();
    none("loading, slow");
    cleanup();
    vi.useRealTimers();

    // Signed in, its own token: the hanging read above is still in flight for the first.
    window.localStorage.clear();
    signIn("answered-token");
    serve("active");
    render(<LandingRoute />);
    await waitFor(() => {
      expect(landing()).toHaveAttribute("data-account", "signed-in");
    }, SLOW);
    none("signed in");
    cleanup();

    // A failed read with a stored session counts as signed in.
    window.localStorage.clear();
    signIn("another-token");
    vi.stubGlobal("fetch", vi.fn(() => Promise.reject(new TypeError("Failed to fetch"))));
    render(<LandingRoute />);
    await waitFor(() => {
      expect(landing()).toHaveAttribute("data-account", "signed-in");
    }, SLOW);
    none("failed read");
  });
});

// #9365: the fan's card back is the one the account has equipped.

describe("R9365000 the fan's card back is the equipped one", () => {
  /** An active account owning `owned` of the account cosmetics; `held` keeps `/api/cosmetics` unanswered until `answer`. */
  function serveOwning(owned: readonly string[], held = false): { asked: () => number; answer: () => Promise<void> } {
    let release: () => void = () => {};
    const gate = held
      ? new Promise<void>((done) => {
          release = done;
        })
      : Promise.resolve();
    serve("active");
    const rest = globalThis.fetch;
    let asked = 0;
    const reads: Promise<Response>[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn((input: unknown, init?: RequestInit) => {
        const url = typeof input === "string" ? input : String((input as URL).href ?? input);
        if (!url.endsWith("/api/cosmetics")) return rest(input as string, init);
        asked += 1;
        const read = gate.then(() => jsonResponse(200, { account: owned, cards: [] }));
        reads.push(read);
        return read;
      }),
    );
    return {
      asked: () => asked,
      answer: async () => {
        release();
        await act(async () => {
          await Promise.all(reads);
          // The body is read and handed to the provider after the response resolves.
          await new Promise((done) => setTimeout(done, 0));
        });
      },
    };
  }

  function fanBack(): { slot: HTMLElement; back: Element } {
    const slot = screen.getByTestId(landingFanCardTestid(FAN_CARDS - 1));
    const back = slot.querySelector(".cf-back");
    if (back === null) throw new Error("the fan draws no card back");
    return { slot, back };
  }

  const wearing = (): string | null => fanBack().back.getAttribute("data-card-back");

  async function signedIn(): Promise<void> {
    await waitFor(() => {
      expect(landing()).toHaveAttribute("data-account", "signed-in");
    }, SLOW);
  }

  beforeEach(() => {
    resetCosmeticsForTests();
    resetOwnedFullArtForTests();
  });

  afterEach(() => {
    resetCosmeticsForTests();
    resetOwnedFullArtForTests();
  });

  it("R9365000 the fan's back is the equipped card back, and the Standard back with none equipped", async () => {
    signIn();
    const server = serveOwning(["card-back-clockwork"]);
    writeCosmetics({ cardBack: "card-back-clockwork" });
    render(<LandingRoute cosmeticsGated />);

    await waitFor(() => {
      expect(wearing()).toBe("card-back-clockwork");
    }, SLOW);
    expect(server.asked()).toBe(1);
    const { slot, back } = fanBack();
    expect(back.closest('[aria-hidden="true"]'), "the card back is aria-hidden").not.toBeNull();
    expect(slot.textContent).toBe("");

    act(() => {
      writeCosmetics({ cardBack: "card-back-standard" });
    });
    expect(fanBack().back).not.toHaveAttribute("data-card-back");
  });

  it("R9365000 a back the account does not own, or an unknown id, draws the Standard back", async () => {
    signIn();
    const server = serveOwning(["card-back-clockwork"]);
    writeCosmetics({ cardBack: "card-back-nebula" });
    render(<LandingRoute cosmeticsGated />);
    await signedIn();
    await waitFor(() => {
      expect(server.asked()).toBe(1);
    }, SLOW);
    await server.answer();

    expect(wearing()).toBeNull();
    act(() => {
      writeCosmetics({ cardBack: "card-back-from-a-newer-client" });
    });
    expect(wearing()).toBeNull();
    // The answer was in: the owned one is worn at once.
    act(() => {
      writeCosmetics({ cardBack: "card-back-clockwork" });
    });
    expect(wearing()).toBe("card-back-clockwork");
  });

  it("R9365000 signed out, any stored back draws the Standard back", async () => {
    // A starter is every account's (§14.2), but a visitor has none: nor does an ungated build wear it.
    for (const [stored, gated] of [
      ["card-back-starfield", true],
      ["card-back-clockwork", true],
      ["card-back-starfield", false],
      ["card-back-clockwork", false],
    ] as const) {
      const fetched = vi.fn((_input: unknown) =>
        Promise.resolve(jsonResponse(401, { error: { code: "unauthorized", message: "sign in first" } })),
      );
      vi.stubGlobal("fetch", fetched);
      writeCosmetics({ cardBack: stored });
      render(<LandingRoute cosmeticsGated={gated} />);
      await screen.findByTestId(landingTestid.signIn, undefined, SLOW);

      expect(wearing(), `${stored}, gated ${String(gated)}`).toBeNull();
      expect(fetched.mock.calls.filter(([input]) => String(input).endsWith("/api/cosmetics"))).toEqual([]);
      cleanup();
    }
  });

  it("R9365000 the fan is dealt before the ownership read answers", async () => {
    signIn();
    const server = serveOwning(["card-back-clockwork"], true);
    writeCosmetics({ cardBack: "card-back-clockwork" });
    render(<LandingRoute cosmeticsGated />);
    await signedIn();
    await waitFor(() => {
      expect(server.asked()).toBe(1);
    }, SLOW);

    expect(shownIds().every((id) => id !== "")).toBe(true);
    expect(wearing()).toBeNull();
    const dealt = shownIds();
    const { slot } = fanBack();

    await server.answer();
    expect(wearing()).toBe("card-back-clockwork");
    expect(shownIds()).toEqual(dealt);
    expect(fanBack().slot).toBe(slot);
  });

  it("R9365000 equipping another back changes the fan's back and deals no new hand", async () => {
    signIn();
    serveOwning(["card-back-clockwork", "card-back-nebula"]);
    render(<LandingRoute cosmeticsGated />);
    await signedIn();
    const dealt = shownIds();
    const { slot } = fanBack();
    expect(wearing()).toBeNull();

    // This tab.
    act(() => {
      writeCosmetics({ cardBack: "card-back-clockwork" });
    });
    await waitFor(() => {
      expect(wearing()).toBe("card-back-clockwork");
    }, SLOW);

    // Another tab: it writes storage, and this one is told.
    act(() => {
      window.localStorage.setItem(COSMETICS_SETTINGS_KEY, JSON.stringify({ cardBack: "card-back-nebula" }));
      window.dispatchEvent(new StorageEvent("storage", { key: COSMETICS_SETTINGS_KEY }));
    });
    expect(wearing()).toBe("card-back-nebula");

    expect(shownIds()).toEqual(dealt);
    expect(fanBack().slot).toBe(slot);
    // Only the back changes: the faces wear no foil, finish or border.
    const fan = screen.getByTestId(landingTestid.fan);
    expect(fan.querySelector("[data-cosmetic-foil], [data-finish], [data-frame]")).toBeNull();
  });
});

describe("R9366000 the fan's cards wear what is equipped on them", () => {
  type Row = { cardId: string; cosmeticId: string };
  type Picks = Record<string, { foil?: string; finish?: string; border?: string; fullArt?: boolean | string }>;

  /** The ledger rows that own `ids` on `cardId`. */
  const rows = (cardId: string, ...ids: string[]): Row[] => ids.map((cosmeticId) => ({ cardId, cosmeticId }));

  /**
   * An active account that owns `owned`, holds `picks` and wears `stamps`; `ledger` "held" keeps
   * `/api/cosmetics` unanswered until `answer`, "fail" fails it.
   */
  function serveAccount({
    owned = [],
    picks = {},
    stamps = {},
    ledger = "ok",
  }: { owned?: Row[]; picks?: Picks; stamps?: Record<string, number>; ledger?: "ok" | "held" | "fail" } = {}) {
    let release: () => void = () => {};
    const gate =
      ledger === "held"
        ? new Promise<void>((done) => {
            release = done;
          })
        : Promise.resolve();
    serve("active");
    const rest = globalThis.fetch;
    const account = { picks: { ...picks }, stamps: { ...stamps }, ledgerReads: 0 };
    const cardsOf = () => ({ cards: Object.entries(account.picks).map(([cardId, pick]) => ({ cardId, ...pick })) });
    const stampsOf = () => ({
      cards: Object.entries(account.stamps).map(([cardId, stamp]) => ({ cardId, plays: 999, level: 5, stamp })),
    });
    const reads: Promise<unknown>[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn((input: unknown, init?: RequestInit) => {
        const url = typeof input === "string" ? input : String((input as URL).href ?? input);
        const body = (): Record<string, unknown> => JSON.parse(String(init?.body)) as Record<string, unknown>;
        if (url.endsWith("/api/cosmetics")) {
          account.ledgerReads += 1;
          const read = gate.then(() =>
            ledger === "fail"
              ? jsonResponse(500, { error: { code: "internal", message: "no ledger" } })
              : jsonResponse(200, { account: [], cards: owned }),
          );
          reads.push(read);
          return read;
        }
        if (url.endsWith("/api/card-picks/upload")) return Promise.resolve(jsonResponse(200, cardsOf()));
        if (url.endsWith("/api/card-picks")) {
          if (init?.method === "PUT") {
            const { cardId, ...change } = body();
            const next: Record<string, unknown> = { ...account.picks[String(cardId)] };
            for (const [field, value] of Object.entries(change)) {
              if (value === null) Reflect.deleteProperty(next, field);
              else next[field] = value;
            }
            account.picks[String(cardId)] = next;
          }
          return Promise.resolve(jsonResponse(200, cardsOf()));
        }
        if (url.endsWith("/api/proficiency/stamp")) {
          const { cardId, stamp } = body();
          account.stamps[String(cardId)] = Number(stamp);
          return Promise.resolve(jsonResponse(200, stampsOf()));
        }
        if (url.endsWith("/api/proficiency")) return Promise.resolve(jsonResponse(200, stampsOf()));
        return rest(input as string, init);
      }),
    );
    return {
      account,
      answer: async () => {
        release();
        await settle({ macrotasks: 5 });
        await Promise.all(reads);
      },
    };
  }

  const fanCard = (slot: number): HTMLElement => screen.getByTestId(landingFanCardTestid(slot));

  /** What the face under `root` wears, in the attributes the sheets read. */
  function wears(root: ParentNode): Record<string, string | null> {
    const face = root.querySelector(".cf");
    if (face === null) throw new Error("no face");
    return {
      foil: face.getAttribute("data-cosmetic-foil"),
      finish: face.getAttribute("data-finish"),
      border: face.getAttribute("data-frame"),
      version: face.getAttribute("data-version"),
      fullArt: face.getAttribute("data-full-art"),
      stamp: face.querySelector("[data-stamp]")?.getAttribute("data-stamp") ?? null,
    };
  }

  const DEFAULTS = { foil: null, finish: null, border: null, stamp: null };
  const FOILED = { foil: "foil-glitter", finish: "finish-velvet", border: "border-stone" } as const;

  /** The first seed whose Core deal has `wanted`, and that deal. */
  function seedWith(wanted: (hand: FanFace[]) => boolean): { seed: number; hand: FanFace[] } {
    for (let seed = 1; seed < 2_000; seed += 1) {
      const hand = coreDeal(seeded(seed));
      if (wanted(hand)) return { seed, hand };
    }
    throw new Error("no seed deals such a hand");
  }

  /** A hand whose first card is not Mythic and has a full art, which the setting prints. */
  const fullArtFirst = () => seedWith(([first]) => first !== undefined && isFullArtCard(first.def.id) && first.def.rarity !== "Mythic");
  /** A hand whose first card prints words and no rarity foil. */
  const plainFirst = () =>
    seedWith(([first]) => first !== undefined && !isFullArtCard(first.def.id) && first.def.rarity !== "Mythic");

  beforeEach(() => {
    resetCardPicksSyncForTests();
    resetProficiencySyncForTests();
    resetProficiencyForTests();
    resetCosmeticsForTests();
    resetOwnedFullArtForTests();
    clearReadCache();
    writeCardSettings(CARD_SETTINGS_DEFAULTS);
  });

  afterEach(() => {
    cleanup();
    resetCardPicksSyncForTests();
    resetProficiencySyncForTests();
    resetProficiencyForTests();
    resetCosmeticsForTests();
    resetOwnedFullArtForTests();
  });

  /** The fan of an active account, its ledger, picks and stamps read. */
  async function renderSignedIn(seed: number, gated = true): Promise<void> {
    signIn();
    render(<LandingRoute cosmeticsGated={gated} random={seeded(seed)} />);
    await waitFor(() => {
      expect(landing()).toHaveAttribute("data-account", "signed-in");
    }, SLOW);
    await settle({ macrotasks: 5 });
  }

  it("R9366000 a fan card wears its owned foil, finish and border, its version or full art, and its stamp", async () => {
    const { seed, hand } = plainFirst();
    const [first, second] = hand.map(({ def }) => def.id);
    if (first === undefined || second === undefined) throw new Error("four cards");
    serveAccount({
      owned: rows(first, FOILED.foil, FOILED.finish, FOILED.border),
      picks: { [first]: { ...FOILED } },
      stamps: { [first]: 2 },
    });
    await renderSignedIn(seed);
    await waitFor(() => {
      expect(wears(fanCard(0))).toMatchObject({ ...FOILED, stamp: "2" });
    }, SLOW);
    // The other cards are as before.
    expect(wears(fanCard(1))).toMatchObject(DEFAULTS);
    expect(shownIds()).toEqual(hand.map(({ def }) => def.id));
  });

  it("R9366000 an equipped full art the setting would not print is printed, and a stamp alone keeps an owned one", async () => {
    const { seed, hand } = fullArtFirst();
    const first = at0(hand);
    writeCardSettings({ ...CARD_SETTINGS_DEFAULTS, fullArt: false });
    serveAccount({ owned: rows(first, "version-full-art"), picks: { [first]: { fullArt: true } }, stamps: { [first]: 1 } });
    await renderSignedIn(seed);
    await waitFor(() => {
      expect(wears(fanCard(0))).toMatchObject({ version: "version-full-art", fullArt: "true", stamp: "1" });
    }, SLOW);
  });

  it("R9366000 a card with nothing equipped, or only default picks, draws exactly as before, full art included", async () => {
    const { seed, hand } = fullArtFirst();
    const first = at0(hand);
    render(<LandingRoute cosmeticsGated random={seeded(seed)} />);
    const before = [0, 1, 2, 3].map((slot) => fanCard(slot).innerHTML);
    expect(wears(fanCard(0))).toMatchObject({ ...DEFAULTS, fullArt: "true" });
    cleanup();

    // The account owns no full art, holds "none" picks and no stamp: every card is still a visitor's.
    serveAccount({ picks: { [first]: { foil: "foil-none", finish: "finish-plain", border: "border-standard" } } });
    await renderSignedIn(seed);
    expect([0, 1, 2, 3].map((slot) => fanCard(slot).innerHTML)).toEqual(before);
  });

  it("R9366000 picks and stamps held only by the account show on the home screen", async () => {
    const { seed, hand } = plainFirst();
    const first = at0(hand);
    expect(window.localStorage.getItem(CARD_PICKS_SETTINGS_KEY)).toBeNull();
    serveAccount({ owned: rows(first, "finish-velvet"), picks: { [first]: { finish: "finish-velvet" } }, stamps: { [first]: 3 } });
    await renderSignedIn(seed);
    await waitFor(() => {
      expect(wears(fanCard(0))).toMatchObject({ finish: "finish-velvet", stamp: "3" });
    }, SLOW);
  });

  it("R9366000 an unowned pick is not worn, and until the ownership read answers, or if it fails, the fan draws as before", async () => {
    const { seed, hand } = fullArtFirst();
    const first = at0(hand);
    const picks: Picks = { [first]: { ...FOILED } };
    // Unowned: the picks are not worn, and the card is the viewer's copy, which owns no full art.
    serveAccount({ picks });
    await renderSignedIn(seed);
    await waitFor(() => {
      expect(wears(fanCard(0))).toMatchObject({ ...DEFAULTS, fullArt: null });
    }, SLOW);
    cleanup();

    for (const ledger of ["held", "fail"] as const) {
      resetCardPicksSyncForTests();
      resetProficiencySyncForTests();
      resetOwnedFullArtForTests();
      clearReadCache();
      const server = serveAccount({ owned: rows(first, FOILED.foil, FOILED.finish, FOILED.border), picks, ledger });
      await renderSignedIn(seed);
      expect(wears(fanCard(0)), ledger).toMatchObject({ ...DEFAULTS, fullArt: "true" });
      expect(server.account.ledgerReads, ledger).toBe(1);
      if (ledger === "held") {
        const dealt = shownIds();
        await server.answer();
        await waitFor(() => {
          expect(wears(fanCard(0))).toMatchObject(FOILED);
        }, SLOW);
        expect(shownIds()).toEqual(dealt);
      }
      cleanup();
    }
  });

  it("R9366000 signed out, stored picks change neither the faces nor the hand dealt", async () => {
    // From the shipped pool, a hand with KY's Papaya, which does not fit by its words.
    withGames(ROTATION_MIN_GAMES);
    const shipped = (seed: number) =>
      dealLandingFan(seeded(seed), shippedPool(), favoringFullArt(featureWeight, true), true);
    let seed = 1;
    while (seed < 5_000 && !shipped(seed).some(({ def }) => def.id === "classicplus-062")) seed += 1;
    const expected = shipped(seed).map(({ def }) => def.id);
    expect(expected).toContain("classicplus-062");

    for (const gated of [true, false]) {
      const unsigned = vi.fn(() => Promise.resolve(jsonResponse(401, { error: { code: "unauthorized", message: "sign in first" } })));
      vi.stubGlobal("fetch", unsigned);
      render(<LandingRoute cosmeticsGated={gated} random={seeded(seed)} />);
      const clean = [0, 1, 2, 3].map((slot) => fanCard(slot).innerHTML);
      expect(shownIds()).toEqual(expected);
      cleanup();

      act(() => {
        for (const id of expected) writeCardPick(id, "foil", "foil-glitter");
        writeCardFullArt("classicplus-062", false);
      });
      render(<LandingRoute cosmeticsGated={gated} random={seeded(seed)} />);
      await settle({ macrotasks: 5 });
      expect(shownIds()).toEqual(expected);
      expect([0, 1, 2, 3].map((slot) => fanCard(slot).innerHTML)).toEqual(clean);
      cleanup();
      resetCosmeticsForTests();
      window.localStorage.removeItem(CARD_PICKS_SETTINGS_KEY);
    }
  });

  it("R9366000 the Radiant card wears no foil, finish or border, and a Mythic in its rarity foil no cosmetic foil", async () => {
    writeCardSettings({ ...CARD_SETTINGS_DEFAULTS, rarityFoil: true });
    const { seed, hand } = seedWith((cards) => cards.some(({ def, radiant }) => def.rarity === "Mythic" && !radiant));
    const picks: Picks = Object.fromEntries(hand.map(({ def }) => [def.id, { ...FOILED }]));
    serveAccount({ owned: hand.flatMap(({ def }) => rows(def.id, FOILED.foil, FOILED.finish, FOILED.border)), picks });
    await renderSignedIn(seed);
    const mythic = hand.findIndex(({ def, radiant }) => def.rarity === "Mythic" && !radiant);
    await waitFor(() => {
      expect(wears(fanCard(mythic))).toMatchObject({ finish: FOILED.finish, border: FOILED.border });
    }, SLOW);
    expect(wears(fanCard(mythic)).foil).toBeNull();
    const radiant = hand.findIndex((face) => face.radiant);
    expect(wears(fanCard(radiant))).toMatchObject({ foil: null, finish: null, border: null });
  });

  it("R9366000 the touch-hold preview, the detail view and the outgoing card wear the fan card's look", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const { seed, hand } = plainFirst();
    const first = at0(hand);
    serveAccount({ owned: rows(first, FOILED.foil, FOILED.finish, FOILED.border), picks: { [first]: { ...FOILED } }, stamps: { [first]: 4 } });
    await renderSignedIn(seed);
    await waitFor(() => {
      expect(wears(fanCard(0))).toMatchObject(FOILED);
    }, SLOW);
    const look = wears(fanCard(0));
    expect(look.stamp).toBe("4");

    const face = fanCard(0);
    fireEvent.pointerDown(face, { pointerType: "touch", pointerId: 1, isPrimary: true, button: 0 });
    act(() => {
      vi.advanceTimersByTime(LONG_PRESS_MS);
    });
    expect(wears(screen.getByTestId(INSPECT_HOVER))).toEqual(look);
    fireEvent.pointerUp(face, { pointerType: "touch", pointerId: 1 });
    act(() => {
      vi.advanceTimersByTime(1_000);
    });

    fireEvent.click(face);
    await act(async () => {
      await vi.dynamicImportSettled();
    });
    const detail = await screen.findByTestId(INSPECT_DETAIL, undefined, SLOW);
    expect(wears(detail)).toEqual(look);
    fireEvent.keyDown(document, { key: "Escape" });
    await waitFor(() => {
      expect(screen.queryByTestId(INSPECT_DETAIL)).toBeNull();
    }, SLOW);
    act(() => {
      (document.activeElement as HTMLElement | null)?.blur();
      fireEvent.mouseLeave(screen.getByTestId(landingTestid.fan));
    });

    act(() => {
      vi.advanceTimersByTime(ROTATION_INTERVAL_MS);
    });
    const ghost = screen.getByTestId(landingTestid.fanLeaving);
    expect(ghost.getAttribute("data-def-id")).toBe(first);
    expect(wears(ghost)).toEqual(look);
  });

  it("R9366000 a pick changed in this tab or another redraws the card, deals no new hand and keeps its element", async () => {
    const { seed, hand } = plainFirst();
    const first = at0(hand);
    const server = serveAccount({ owned: rows(first, "finish-velvet", "border-stone"), stamps: { [first]: 1 } });
    await renderSignedIn(seed);
    await waitFor(() => {
      expect(wears(fanCard(0)).stamp).toBe("1");
    }, SLOW);
    const dealt = shownIds();
    const element = fanCard(0);

    // This tab.
    act(() => {
      writeCardPick(first, "finish", "finish-velvet");
      writeOwnStamp(first, 2);
    });
    expect(wears(element)).toMatchObject({ finish: "finish-velvet", stamp: "2" });

    // Another tab: a pick lands in storage, and a stamp on the account.
    act(() => {
      window.localStorage.setItem(CARD_PICKS_SETTINGS_KEY, JSON.stringify({ [first]: { border: "border-stone" } }));
      window.dispatchEvent(new StorageEvent("storage", { key: CARD_PICKS_SETTINGS_KEY }));
    });
    expect(wears(element)).toMatchObject({ finish: null, border: "border-stone" });
    await settle({ macrotasks: 5 });
    server.account.stamps[first] = 3;
    act(() => {
      window.dispatchEvent(new StorageEvent("storage", { key: STAMPS_CHANGED_KEY }));
    });
    await waitFor(() => {
      expect(wears(element).stamp).toBe("3");
    }, SLOW);

    expect(fanCard(0)).toBe(element);
    expect(shownIds()).toEqual(dealt);
  });

  it("R9366000 a moving cosmetic holds still under reduced motion", async () => {
    const { seed, hand } = plainFirst();
    const first = at0(hand);
    setReducedMotion(true);
    serveAccount({ owned: rows(first, FOILED.foil), picks: { [first]: { foil: FOILED.foil } } });
    await renderSignedIn(seed);
    await waitFor(() => {
      expect(wears(fanCard(0)).foil).toBe(FOILED.foil);
    }, SLOW);
    expect(fanCard(0).querySelector(".cf")).toHaveAttribute("data-cosmetic-motion", "static");
  });
});
