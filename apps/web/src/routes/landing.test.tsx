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
import { COSMETICS_SETTINGS_KEY, resetCosmeticsForTests, writeCosmetics } from "../cards/cosmetics.ts";
import { resetOwnedFullArtForTests } from "../cards/ownedFullArt.ts";
import { INSPECT_DETAIL, INSPECT_HOVER } from "../cards/inspect/testids.ts";
import { formatNumber, resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { paths } from "../net/navigate.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import { REDUCED_MOTION_QUERY } from "../settings/motion.ts";
import { setReducedMotion } from "../test/setup.ts";
import { expectSkeleton } from "../test/skeleton.ts";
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
import { DEV_PANEL_HIDDEN_QUERY } from "./devPanel.ts";

const { App } = await import("../main.tsx");

const FAN_CARDS = 5;

/** R1017002: the page's deal and swap below R639's threshold, with full art on (the default). */
const coreDeal = (random: RandomSource): FanFace[] => dealLandingFan(random, corePool(), favoringFullArt(EVEN, true), true);
const coreSwap = (hand: readonly FanFace[], slot: number, random: RandomSource): FanFace[] =>
  rotateFan(hand, slot, random, corePool(), favoringFullArt(EVEN, true), true);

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
            needsInviteCode: false,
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

/** R3156000: this window is a computer's, no phone's or tablet's (`DEV_PANEL_HIDDEN_QUERY`). */
function onComputer(): void {
  const original = window.matchMedia;
  vi.stubGlobal("matchMedia", (query: string) =>
    query === DEV_PANEL_HIDDEN_QUERY ? ({ ...original(query), media: query, matches: false } as MediaQueryList) : original(query),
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

  it("R3156000 R7327000 a dev account on a computer gets the shell's one Dev button, before Account", async () => {
    onComputer();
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

  it("R3156000 a player the server does not call a dev account gets no Dev button, on a computer too", async () => {
    onComputer();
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
    // The invite-only sentence lives on `/invite` and `/play`, not beside the doors.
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
    act(() => {
      vi.advanceTimersByTime(ROTATION_INTERVAL_MS);
    });
    expect(shownIds()).not.toEqual(dealt);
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
    // The six stats this tally has, with the words each says.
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
              needsInviteCode: false,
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

// #9230: what the game is, below the first screen, for a visitor with no account.

const ABOUT_LINKS = [
  ["Practice", paths.practice],
  ["Tutorial", paths.tutorial],
  ["Almanac", paths.almanac],
  ["Patch notes", paths.patchNotes],
] as const;

describe("R9230000 the home page says what the game is", () => {
  it("R9230000 signed out, the home page describes the game and links Practice, the Tutorial, the Almanac and the patch notes", async () => {
    render(<LandingRoute />);
    const about = await screen.findByTestId(landingTestid.about, undefined, SLOW);
    expect(landing()).toHaveAttribute("data-account", "anonymous");
    expect(about).toHaveAccessibleName("About JackiOh");
    expect(about.firstElementChild).toHaveTextContent("JackiOh is a 1v1 card game where you summon Units into lanes");
    expect(within(about).getAllByRole("heading", { level: 2 }).map((heading) => heading.textContent)).toEqual([
      "How it plays",
      "Ways to play",
    ]);
    const links = within(about).getAllByRole("link");
    expect(links.map((link) => [link.textContent, link.getAttribute("href")])).toEqual(ABOUT_LINKS);
    // R2122000: a row of controls, not running text, so each takes 44 px under a finger (spec 47 measures it).
    for (const link of links) expect(link.closest("p, label"), link.textContent).toBeNull();
    // Below the first screen: the hero is unchanged and the floor follows.
    expect(about.previousElementSibling).toHaveClass("landing-hero");
    expect(about.nextElementSibling).toHaveClass("landing-floor");

    for (const [name, path] of ABOUT_LINKS) {
      at("/");
      const notPrevented = fireEvent.click(within(about).getByRole("link", { name }), { button: 0 });
      expect(window.location.pathname, name).toBe(path);
      expect(notPrevented, name).toBe(false);
    }
  });

  it("R9230000 signed in, and while the account loads, the home page draws no About section", async () => {
    const none = (): void => {
      expect(screen.queryByTestId(landingTestid.about)).toBeNull();
    };

    // Loading, past the slow notice that offers Account.
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    signIn();
    serve("hang");
    render(<LandingRoute />);
    expect(landing()).toHaveAttribute("data-account", "loading");
    none();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(GATE_SLOW_NOTICE_SECONDS * 1000);
    });
    expect(screen.getByTestId(landingTestid.account)).toBeInTheDocument();
    none();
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
    none();
    cleanup();

    // A failed read with a stored session counts as signed in.
    window.localStorage.clear();
    signIn("another-token");
    vi.stubGlobal("fetch", vi.fn(() => Promise.reject(new TypeError("Failed to fetch"))));
    render(<LandingRoute />);
    await waitFor(() => {
      expect(landing()).toHaveAttribute("data-account", "signed-in");
    }, SLOW);
    none();
  });

  it("R9230000 the About section follows a language switch", async () => {
    render(<LandingRoute />);
    const about = await screen.findByTestId(landingTestid.about, undefined, SLOW);
    try {
      await act(async () => {
        await setLocale("zh-CN");
      });
      expect(within(about).getByRole("heading", { name: "玩法规则" })).toBeInTheDocument();
      expect(within(about).getByRole("link", { name: "练习模式" })).toHaveAttribute("href", paths.practice);
      expect(about).not.toHaveTextContent("How it plays");
    } finally {
      act(() => {
        resetLocaleForTests();
      });
    }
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
