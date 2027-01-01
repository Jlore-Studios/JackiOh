// R3728000–R3728002 (#3728): the menus' shell, driven through `App` with a stubbed server. jsdom ignores the cascade,
// so widths and insets are read from shell/menu-shell.css; e2e specs 46, 47, 51 and 38 measure the drawn shell.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";

import {
  MATCH_FOUND_NAV_DELAY_MS,
  QUEUE_ENDED_AFTER_READS,
  QUEUE_POPULATION_POLL_SECONDS,
  SERIES_POLL_SECONDS,
} from "@jackioh/server-config";
import { resetAudioSettingsForTests, writeAudioSettings } from "../audio/settings.ts";
import { languageOfferTestid } from "../i18n/LanguageOffer.tsx";
import { initLocale, resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { API_UNREACHABLE_MESSAGE } from "../net/api.ts";
import { COUNTRY_PATH } from "../net/countryPath.ts";
import { askForLanguageOffer, resetLanguageOfferForTests } from "../net/languageOffer.ts";
import { PHONE_SHEET_QUERY, over, upTo } from "../breakpoints.ts";
import { useMarkBoardShown } from "../game/boardShown.ts";
import { LOBBY_UNREACHABLE_AFTER_READS, MATCH_FOUND_STATUS, QUEUE_FORMAT_KEY, forgetQueued, readQueued, rememberQueued } from "../net/liveGame.ts";
import { waitWords } from "../net/queueReadout.ts";
import { currentPath, navigate, paths } from "../net/navigate.ts";
import { clearReadCache } from "../net/readCache.ts";
import { forgetRoomLink } from "../net/roomLink.ts";
import { gameBannerTestid } from "../routes/GameBanner.tsx";
import { SETTINGS_SYNC_DEBOUNCE_MS, SETTINGS_SYNC_STORAGE_KEY, __resetSettingsSyncForTests } from "../settings/accountSync.ts";
import { resetVisibility, setVisibility } from "../test/setup.ts";
import { settle } from "../test/settle.ts";
import { restoreWakeLock, stubWakeLock } from "../test/wakeLock.ts";
import { at, meBody, must, refusal, signIn, stubServer, type Reply, type StubServer } from "../test/stubServer.ts";
import { friendsTestid } from "../together/testids.ts";
import { useMenuShell } from "./context.ts";
import { MenuShell, menuShellOn } from "./MenuShell.tsx";
import { QUEUE_CLOCK_TICK_MS, QueueBanner, queueClock } from "./QueueBanner.tsx";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { menuShellTestid } from "./testids.ts";

const { App, resetUsernamePromptForTests } = await import("../main.tsx");

const SLOW = { timeout: 8_000 } as const;
const TEST_MS = 15_000;

const SRC = join(dirname(fileURLToPath(import.meta.url)), "..");
const sheet = (file: string): string => readFileSync(join(SRC, file), "utf8").replace(/\/\*[\s\S]*?\*\//g, " ");

function block(css: string, selector: string, from = 0): string {
  const start = css.indexOf(`${selector} {`, from);
  expect(start, selector).toBeGreaterThanOrEqual(0);
  return css.slice(css.indexOf("{", start) + 1, css.indexOf("}", start));
}

/** A sheet's `@media` queries, in order (#4009: the class plus whitespace rescans a brace-free run). */
function mediaQueries(css: string): string[] {
  const out: string[] = [];
  let at = 0;
  for (;;) {
    const found = css.indexOf("@media", at);
    if (found === -1) return out;
    let i = found + "@media".length;
    while (/\s/.test(css.charAt(i))) i++;
    const open = css.indexOf("{", i);
    if (open === -1) return out;
    if (open > i) {
      out.push(css.slice(i, open).trim());
      at = open + 1;
    } else {
      at = found + 1;
    }
  }
}

// R7326001: practice's setup is a menu inside the shell, though its path is a board's (isBoardPath).
const OUTSIDE_SHELL: Readonly<Record<string, string>> = {
  hotseat: "a dev screen, a hotseat board",
  duosDev: "a dev screen, the four-seat co-op board",
  fxGallery: "a dev screen, the motif gallery's fixture board",
  puzzleDev: "a dev screen, a puzzle's board (R8355000)",
  battlegroundsDev: "a dev screen, a Battlegrounds game against bots (#9260)",
  jlardsDev: "a dev screen, a game of Jlore Jlards from both seats (#10376)",
  match: "a match's board",
  series: "a Conquest series between its games, part of a game's flow",
  watch: "a friend's game, watched on a board",
  duos: "a co-op match's board",
  dailyGame: "a daily game's board (#3727)",
  battlegroundsGame: "a Battlegrounds game's board (#9262)",
};

/** R9586000: the live screens, by their name in `paths`; every other path stays translatable. */
const UNTRANSLATED: readonly string[] = [
  "practice",
  "tutorial",
  "dungeon",
  "assault",
  "tower",
  "towerInfiniteAssault",
  "puzzles",
  "puzzlesInfinite",
  "puzzlesDaily",
  "puzzlesRush",
  "puzzlesBattle",
  "puzzlesHall",
  "jlardsPractice",
  "hotseat",
  "match",
  "series",
  "watch",
  "duos",
  "lobby",
  "dailyGame",
  "duosDev",
  "fxGallery",
  "puzzleDev",
  "battlegroundsLobby",
  "battlegroundsGame",
  "battlegroundsDev",
  "jlardsDev",
];

function serve(over: Parameters<typeof meBody>[0] = {}): StubServer {
  return stubServer((call) => {
    if (call.path === "/api/auth/me") return { status: 200, body: meBody(over) };
    if (call.method === "DELETE" && call.path === "/api/queue") return { status: 200, body: { cancelled: true } };
    if (call.method === "POST" && call.path === "/api/presence") return { status: 204 };
    return undefined;
  });
}

beforeEach(() => {
  window.localStorage.clear();
  clearReadCache();
  forgetRoomLink();
  forgetQueued();
  resetUsernamePromptForTests();
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  forgetQueued();
  forgetRoomLink();
  window.localStorage.clear();
});

describe("R3728000 which screens the shell holds", () => {
  it(
    "R3728000 R7326001 R7363000 R9586000 every path in paths renders inside the shell unless it is a board (practice's setup aside), the series screen or a dev screen, in one main landmark either way, which refuses page translation on a live screen",
    () => {
      signIn("tok-walk");
      serve();
      const entries = Object.entries(paths);
      expect(entries.length).toBeGreaterThan(30);
      for (const [name, value] of entries) {
        // One argument every path that takes one accepts: an id, or a Collection section.
        const path = typeof value === "function" ? value("cards") : value;
        at(path);
        render(<App />);
        const inside = screen.queryByTestId(menuShellTestid.root) !== null;
        const reason = OUTSIDE_SHELL[name];
        expect(inside, `${name} (${path})${reason === undefined ? "" : `: ${reason}`}`).toBe(reason === undefined);
        expect(menuShellOn(currentPath()), name).toBe(inside);
        // R7363000: the shell's column, else the app's own wrapper, is the page's one `main`.
        expect(document.querySelectorAll("main"), name).toHaveLength(1);
        // R9586000: a live screen's root, and `body` for what is portalled out of it.
        const translate = UNTRANSLATED.includes(name) ? "no" : null;
        expect(document.querySelector("main")?.getAttribute("translate"), name).toBe(translate);
        expect(document.body.getAttribute("translate"), name).toBe(translate);
        cleanup();
      }
      for (const name of [...Object.keys(OUTSIDE_SHELL), ...UNTRANSLATED]) expect(Object.keys(paths), name).toContain(name);

      // A path nothing is at is a menu screen too: its way out is the shell's.
      at("/no-such-menu");
      render(<App />);
      expect(screen.getByTestId(menuShellTestid.root)).toBeInTheDocument();
      expect(menuShellOn("/no-such-menu")).toBe(true);
    },
    60_000,
  );

  it(
    "R3728000 the navigation is Home, Play, Collection, Shop, Friends, the screen's own current",
    () => {
      serve();
      at(paths.collection);
      render(<App />);
      const nav = screen.getByTestId(menuShellTestid.nav);
      expect(nav.tagName).toBe("NAV");
      expect(nav).toHaveAttribute("aria-label", "Main menu");
      const items = Array.from(nav.children);
      expect(items.map((item) => item.getAttribute("data-testid"))).toEqual([
        menuShellTestid.home,
        menuShellTestid.play,
        menuShellTestid.collection,
        menuShellTestid.shop,
        // Signed out, no friends panel can open: Friends is a link to Play together.
        menuShellTestid.friends,
      ]);
      expect(items.map((item) => item.textContent)).toEqual(["Home", "Play", "Collection", "Shop", "Friends"]);
      expect(items.map((item) => item.getAttribute("href"))).toEqual(["/", "/play", "/collection", "/shop", "/together"]);
      expect(items.filter((item) => item.getAttribute("aria-current") === "page")).toEqual([
        screen.getByTestId(menuShellTestid.collection),
      ]);
      // The screen's column comes first, so Tab reaches its Back before the navigation.
      const root = screen.getByTestId(menuShellTestid.root);
      expect(root.firstElementChild).toHaveClass("menu-shell__main");
      // R7363000: and it is the page's `main` landmark, the navigation beside it a `nav`.
      expect(root.firstElementChild?.tagName).toBe("MAIN");
      expect(root.lastElementChild).toBe(nav);

      fireEvent.click(screen.getByTestId(menuShellTestid.shop));
      expect(currentPath()).toBe(paths.shop);
      expect(screen.getByTestId(menuShellTestid.shop)).toHaveAttribute("aria-current", "page");
      expect(screen.getByTestId(menuShellTestid.collection)).not.toHaveAttribute("aria-current");
      expect(screen.getByTestId(menuShellTestid.nav)).toBe(nav);
    },
    TEST_MS,
  );

  it("R3728000 R3728002 a board on screen takes the navigation and the status row away and keeps the screen mounted", () => {
    function Mark(): null {
      useMarkBoardShown();
      return null;
    }
    function Screen({ board }: { board: boolean }): ReactElement {
      const shell = useMenuShell();
      return (
        <div data-testid="screen" data-status={shell?.status === null ? "none" : "row"}>
          {board ? <Mark /> : null}
        </div>
      );
    }
    const view = render(
      <MenuShell path={paths.replays}>
        <Screen board={false} />
      </MenuShell>,
    );
    const shown = screen.getByTestId("screen");
    expect(screen.getByTestId(menuShellTestid.nav)).toBeInTheDocument();
    expect(screen.getByTestId(menuShellTestid.root)).not.toHaveAttribute("data-board");
    expect(shown).toHaveAttribute("data-status", "row");

    view.rerender(
      <MenuShell path={paths.replays}>
        <Screen board />
      </MenuShell>,
    );
    expect(screen.queryByTestId(menuShellTestid.nav)).toBeNull();
    expect(screen.getByTestId(menuShellTestid.root)).toHaveAttribute("data-board");
    expect(screen.getByTestId("screen")).toBe(shown);
    // The board's own rail (the replay player's bar) gets no status row.
    expect(shown).toHaveAttribute("data-status", "none");

    view.rerender(
      <MenuShell path={paths.replays}>
        <Screen board={false} />
      </MenuShell>,
    );
    expect(screen.getByTestId(menuShellTestid.nav)).toBeInTheDocument();
    expect(screen.getByTestId("screen")).toBe(shown);
  });
});

describe("R3728000 the shell's widths and insets", () => {
  const css = sheet("shell/menu-shell.css");

  it("R3728000 the three layouts are the named breakpoints: a rail over 600 px, icons alone to 1024, a tab bar at 600 and under", () => {
    const queries = mediaQueries(css);
    // R7326000: first, the page header's top inset, on a window taller than a phone on its side.
    expect(queries).toEqual([over("short"), over("phone"), `${over("phone")} and ${upTo("tablet")}`, over("tablet"), upTo("phone")]);
    const rail = css.indexOf(`@media ${over("phone")} {`);
    expect(block(css, ".menu-shell:not([data-board])", rail)).toContain("grid-template-columns: var(--shell-rail-w) minmax(0, 1fr);");
    const icons = css.indexOf(`@media ${over("phone")} and ${upTo("tablet")} {`);
    expect(block(css, ".menu-shell:not([data-board])", icons)).toContain("grid-template-columns: var(--shell-rail-icons-w) minmax(0, 1fr);");
    expect(block(css, ".menu-shell .menu-shell__label", icons)).toContain("clip-path: inset(50%);");
    const phone = css.indexOf(`@media ${upTo("phone")} {`);
    expect(block(css, ".menu-shell__nav", phone)).toContain("position: fixed;");
    expect(block(css, ".menu-shell .menu-shell__item")).toContain("min-height: var(--hit-min);");
    expect(block(css, ".menu-shell .menu-shell__item")).toContain("min-width: var(--hit-min);");
  });

  it("R3728000 the rail, the tab bar and the main column keep inside the safe-area insets", () => {
    expect(block(css, ".menu-shell:not([data-board])")).toContain("--shell-top: env(safe-area-inset-top, 0px);");
    expect(block(css, ".menu-shell:not([data-board]) > .menu-shell__main")).toContain("padding-top: var(--shell-top);");
    expect(block(css, ".menu-shell")).toContain("--shell-screen-h: calc(100dvh - var(--shell-top) - var(--shell-bottom));");

    const rail = css.indexOf(`@media ${over("phone")} {`);
    const nav = block(css, ".menu-shell__nav", rail);
    for (const side of ["top", "bottom", "left"]) expect(nav, side).toContain(`env(safe-area-inset-${side})`);
    expect(block(css, ".menu-shell:not([data-board]) > .menu-shell__main", rail)).toContain(
      "padding-right: env(safe-area-inset-right, 0px);",
    );

    const phone = css.indexOf(`@media ${upTo("phone")} {`);
    expect(block(css, ".menu-shell:not([data-board])", phone)).toContain(
      "--shell-bottom: calc(var(--shell-tabbar-h) + env(safe-area-inset-bottom, 0px));",
    );
    const bar = block(css, ".menu-shell__nav", phone);
    for (const side of ["right", "bottom", "left"]) expect(bar, side).toContain(`env(safe-area-inset-${side}, 0px)`);
    expect(bar).toContain("z-index: var(--z-banner);");
    const main = block(css, ".menu-shell:not([data-board]) > .menu-shell__main", phone);
    expect(main).toContain("padding-bottom: var(--shell-bottom);");
    for (const side of ["right", "left"]) expect(main, side).toContain(`padding-${side}: env(safe-area-inset-${side}, 0px);`);

    // R3728001: the drawer, at every width, inside the insets it touches.
    const dialog = sheet("game/dialog.css");
    const drawer = block(dialog, ".dialog-scrim[data-drawer] > .dialog");
    for (const side of ["top", "right", "bottom"]) expect(drawer, side).toContain(`env(safe-area-inset-${side})`);
  });

  it("R3728000 R3734001 R7325000 the toasts at the column's foot are cards of the one stack, a gap above a phone's tab bar", () => {
    // The room beside and under the column: none outside the shell or under a board.
    expect(block(css, ".menu-shell")).toContain("--shell-start: 0px;");
    expect(block(css, ".menu-shell")).toContain("--shell-bottom: 0px;");

    // R7325000: the deck builder's status line and the undo toast have no fixed rules of their own.
    for (const file of ["game/deckbuilder/deckbuilder.css", "game/deckbuilder/workshop.css"]) {
      expect(sheet(file), file).not.toContain(".db-deck-status");
    }
    expect(() => sheet("undo/undo.css")).toThrow();
    const toasts = sheet("toast/toast.css");
    const phone = toasts.indexOf(`@media ${PHONE_SHEET_QUERY} {`);
    expect(phone).toBeGreaterThan(0);
    const shelled = block(toasts, 'body:has(.menu-shell:not([data-board])) .toast-host[data-scope="window"]', phone);
    expect(shelled).toContain("calc(var(--shell-tabbar-h) + env(safe-area-inset-bottom, 0px) + var(--space-4))");
    // Or above a screen's own bar (`keepToastsClear`).
    expect(shelled).toContain("calc(var(--toast-clear-bottom, 0px) + var(--space-4))");
    // Over the bar's layer, so nothing under it takes a card's taps, and under a dialog's.
    const layers = sheet("surfaces.css");
    const layer = (name: string): number => Number(new RegExp(`--z-${name}:\\s*(\\d+);`).exec(layers)?.[1]);
    expect(layer("toast")).toBeGreaterThan(layer("banner"));
    expect(layer("toast")).toBeLessThan(layer("dialog"));
  });
});

describe("R3728002 the status row", () => {
  it(
    "R3728002 the live game shows on the landing and on /privacy's bar",
    async () => {
      signIn("tok-live");
      serve({ currentMatchId: "m-7" });
      at(paths.landing);
      render(<App />);
      const onHome = await screen.findByTestId(gameBannerTestid.live, undefined, SLOW);
      expect(onHome.closest(".landing-banners")).not.toBeNull();
      expect(within(onHome).getByTestId(gameBannerTestid.rejoin)).toHaveAttribute("href", paths.match("m-7"));
      cleanup();

      at(paths.privacy);
      render(<App />);
      const onBar = await screen.findByTestId(gameBannerTestid.live, undefined, SLOW);
      const row = must(onBar.closest<HTMLElement>(".screen-nav__status"), "the status row");
      expect(row.parentElement).toHaveClass("screen-nav");
      expect(row.parentElement?.lastElementChild).toBe(row);
      expect(screen.getAllByTestId(gameBannerTestid.live)).toHaveLength(1);
    },
    TEST_MS,
  );

  it(
    "R8982000 Play opened while the player's bot is in a game stays on Play and names the bot, with no Rejoin and no Abandon",
    async () => {
      vi.useFakeTimers({ shouldAdvanceTime: true });
      onTestFinished(() => {
        vi.useRealTimers();
      });
      signIn("tok-bot");
      const server = serve({ currentSeriesId: null, botGame: { name: "runner" } });
      at(paths.play);
      render(<App />);
      const notice = await screen.findByTestId(gameBannerTestid.bot, undefined, SLOW);
      expect(notice).toHaveTextContent("Your bot runner is playing online.");
      expect(server.to("GET", "/api/auth/me").length).toBeGreaterThan(0);
      expect(screen.queryByTestId(gameBannerTestid.rejoin)).toBeNull();
      expect(screen.queryByTestId(gameBannerTestid.abandon)).toBeNull();
      expect(screen.queryByText(MATCH_FOUND_STATUS)).toBeNull();
      // Longer than a found game waits before it moves the player.
      await act(() => vi.advanceTimersByTimeAsync(MATCH_FOUND_NAV_DELAY_MS));
      expect(currentPath()).toBe(paths.play);
    },
    TEST_MS,
  );

  it(
    "R3728002 R3729001 the queue search shows on every menu screen, /play included, and Cancel dequeues and forgets it",
    async () => {
      signIn("tok-queue");
      const server = serve();
      rememberQueued("bo1");

      at(paths.privacy);
      render(<App />);
      const banner = await screen.findByTestId(menuShellTestid.queue, undefined, SLOW);
      expect(banner).toHaveAttribute("data-mode", "bo1");
      expect(banner).toHaveTextContent("You're in the queue");
      expect(banner).toHaveTextContent("Looking for a Best of 1 opponent…");
      expect(banner.closest(".screen-nav__status")).not.toBeNull();
      expect(within(banner).getByTestId(menuShellTestid.queueLeave)).toHaveTextContent("Cancel");

      // R3729001: /play shows the same search in the same row, one banner.
      fireEvent.click(screen.getByTestId(menuShellTestid.play));
      expect(currentPath()).toBe(paths.play);
      const onPlay = await screen.findByTestId(menuShellTestid.queue, undefined, SLOW);
      expect(onPlay.closest(".screen-nav__status")).not.toBeNull();
      expect(screen.getAllByTestId(menuShellTestid.queue)).toHaveLength(1);
      fireEvent.click(screen.getByTestId(menuShellTestid.home));
      const onHome = await screen.findByTestId(menuShellTestid.queue, undefined, SLOW);
      expect(onHome.closest(".landing-banners")).not.toBeNull();

      fireEvent.click(within(onHome).getByTestId(menuShellTestid.queueLeave));
      await waitFor(() => {
        expect(screen.queryByTestId(menuShellTestid.queue)).toBeNull();
      }, SLOW);
      expect(server.to("DELETE", "/api/queue")).toHaveLength(1);
      expect(readQueued()).toBeNull();
      expect(screen.queryByTestId(menuShellTestid.queueFailed)).toBeNull();
    },
    TEST_MS,
  );

  it("R3728002 R7325000 the challenge toasts are cards of the one stack, on --z-toast inside the insets, clear of the tab bar", () => {
    // R7325000: no stack of its own; the shell places none.
    expect(sheet("together/together.css")).not.toContain(".challenge-toasts");
    expect(sheet("shell/menu-shell.css")).not.toContain("toasts");

    const toasts = sheet("toast/toast.css");
    const host = block(toasts, ".toast-host");
    expect(host).toContain("z-index: var(--z-toast);");
    expect(host).toContain("right: max(var(--space-7), env(safe-area-inset-right));");
    expect(host).toContain("bottom: max(var(--space-7), env(safe-area-inset-bottom), calc(var(--toast-clear-bottom, 0px) + var(--space-5)));");
    // A phone: between the side insets, above the bottom one; in the shell, above the tab bar (the test above).
    const onPhone = block(toasts, ".toast-host", toasts.indexOf(`@media ${PHONE_SHEET_QUERY} {`));
    for (const side of ["left", "right", "bottom"]) expect(onPhone, side).toContain(`env(safe-area-inset-${side})`);
  });
});

describe("R9565000 Cancel that canceled nothing", () => {
  const POLL_MS = SERIES_POLL_SECONDS * 1000;

  afterEach(() => {
    vi.useRealTimers();
  });

  /**
   * `/privacy` on a queue this tab remembers, so the real queue follow runs, on a faked poll clock. The account
   * names an open ticket until Cancel is answered `cancelled: false`, then what `after` says.
   */
  async function cancelTooLate(after: Parameters<typeof meBody>[0]): Promise<StubServer> {
    signIn("tok-too-late");
    const paired = { now: false };
    const server = stubServer((call) => {
      if (call.path === "/api/auth/me") return { status: 200, body: meBody(paired.now ? after : { queued: true }) };
      if (call.method === "DELETE" && call.path === "/api/queue") {
        paired.now = true;
        return { status: 200, body: { cancelled: false } };
      }
      if (call.method === "POST" && call.path === "/api/presence") return { status: 204 };
      return undefined;
    });
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    rememberQueued("bo1");
    at(paths.privacy);
    render(<App />);
    const banner = await screen.findByTestId(menuShellTestid.queue, undefined, SLOW);
    await settle({ advance: 0 });
    fireEvent.click(within(banner).getByTestId(menuShellTestid.queueLeave));
    await waitFor(() => {
      expect(screen.getByTestId(menuShellTestid.queueLeave)).toBeDisabled();
    }, SLOW);
    expect(readQueued()).toBe("bo1");
    return server;
  }

  it(
    "R9565000 Cancel answered cancelled: false keeps the search, disabled, and the follow takes the player to the match",
    async () => {
      await cancelTooLate({ currentMatchId: "match-3", queued: false });
      await settle({ advance: POLL_MS });
      expect(await screen.findByTestId(gameBannerTestid.queueFound, undefined, SLOW)).toHaveTextContent(MATCH_FOUND_STATUS);
      expect(readQueued()).toBeNull();
      await waitFor(() => {
        expect(currentPath()).toBe(paths.match("match-3"));
      }, SLOW);
    },
    TEST_MS,
  );

  it(
    "R9565000 Cancel answered cancelled: false with no game forgets the queue after QUEUE_ENDED_AFTER_READS reads",
    async () => {
      const server = await cancelTooLate({ queued: false });
      for (let read = 1; read < QUEUE_ENDED_AFTER_READS; read += 1) {
        await settle({ advance: POLL_MS });
        expect(screen.getByTestId(menuShellTestid.queueLeave)).toBeDisabled();
        expect(readQueued()).toBe("bo1");
      }
      await settle({ advance: POLL_MS });

      expect(screen.queryByTestId(menuShellTestid.queue)).toBeNull();
      expect(readQueued()).toBeNull();
      expect(screen.queryByTestId(menuShellTestid.queueFailed)).toBeNull();
      expect(server.to("DELETE", "/api/queue")).toHaveLength(1);
    },
    TEST_MS,
  );
});

/** What a screen's bar draws: the shell's status row. */
function StatusRow(): ReactElement {
  return <div data-testid="status-row">{useMenuShell()?.status}</div>;
}

describe("R3729001 the queue banner", () => {
  const POPULATION = { gamesLastHour: 12, expectedWaitSeconds: { bo1: 45, bo3: null, random: 130 } } as const;

  function serveQueue(population: unknown = POPULATION): StubServer {
    return stubServer((call) => {
      if (call.path === "/api/auth/me") return { status: 200, body: meBody({}) };
      if (call.method === "DELETE" && call.path === "/api/queue") return { status: 200, body: { cancelled: true } };
      if (call.method === "GET" && call.path === "/api/queue/population") return { status: 200, body: population };
      return undefined;
    });
  }

  afterEach(() => {
    vi.useRealTimers();
    resetVisibility();
    resetLocaleForTests();
  });

  it.each([paths.play, paths.collection, paths.landing, paths.replays])(
    "R3729001 %s shows the search with its mode, the time waited and the expected wait, and Cancel sends DELETE /api/queue",
    async (path) => {
      signIn("tok-banner");
      const server = serveQueue();
      rememberQueued("random");
      render(
        <MenuShell path={path}>
          <StatusRow />
        </MenuShell>,
      );
      const banner = await screen.findByTestId(menuShellTestid.queue, undefined, SLOW);
      expect(banner).toHaveAttribute("data-mode", "random");
      expect(banner).toHaveTextContent("Looking for a All random opponent…");
      expect(within(banner).getByTestId(menuShellTestid.queueClock).textContent).toMatch(/^\d+:\d{2}$/);
      // 130 seconds are "under 3 minutes": the tile's own words (R640002), for this tab's mode alone.
      await waitFor(() => {
        expect(within(banner).getByTestId(menuShellTestid.queueWait)).toHaveTextContent(waitWords(130));
      }, SLOW);
      expect(within(banner).getByTestId(menuShellTestid.queueWait)).toHaveTextContent("Usually under 3 min");

      fireEvent.click(within(banner).getByTestId(menuShellTestid.queueLeave));
      await waitFor(() => {
        expect(screen.queryByTestId(menuShellTestid.queue)).toBeNull();
      }, SLOW);
      expect(server.to("DELETE", "/api/queue")).toHaveLength(1);
      expect(readQueued()).toBeNull();
    },
    TEST_MS,
  );

  it("R3729001 a mode the server has counted no wait for shows no wait, and a refused Cancel keeps the search on screen", async () => {
    signIn("tok-refused");
    const server = stubServer((call) => {
      if (call.path === "/api/auth/me") return { status: 200, body: meBody({}) };
      if (call.method === "GET" && call.path === "/api/queue/population") return { status: 200, body: POPULATION };
      if (call.method === "DELETE" && call.path === "/api/queue") return refusal(409, "busy", "Not now.");
      return undefined;
    });
    rememberQueued("bo3");
    render(
      <MenuShell path={paths.shop}>
        <StatusRow />
      </MenuShell>,
    );
    const banner = await screen.findByTestId(menuShellTestid.queue, undefined, SLOW);
    await waitFor(() => {
      expect(server.to("GET", "/api/queue/population")).toHaveLength(1);
    }, SLOW);
    expect(within(banner).queryByTestId(menuShellTestid.queueWait)).toBeNull();
    expect(within(banner).getByTestId(menuShellTestid.queueClock)).toBeInTheDocument();

    fireEvent.click(within(banner).getByTestId(menuShellTestid.queueLeave));
    await waitFor(() => {
      expect(server.to("DELETE", "/api/queue")).toHaveLength(1);
    }, SLOW);
    expect(screen.getByTestId(menuShellTestid.queue)).toBeInTheDocument();
    expect(readQueued()).toBe("bo3");
    // The refusal is worded next to the banner, wherever the player is.
    const failed = await screen.findByTestId(menuShellTestid.queueFailed, undefined, SLOW);
    expect(failed).toHaveTextContent("Leaving the queue didn't go through. Not now.");
    expect(failed).toHaveAttribute("role", "alert");
  });

  it("R3792000 the queue banner says the server cannot be reached, for a card-game queue and for Battlegrounds", async () => {
    const NOTICE = "Can't reach the server. Still trying…";
    const FOLLOW_MS = SERIES_POLL_SECONDS * 1000;
    let down = false;
    const server = stubServer((call) => {
      if (call.path === "/api/auth/me") {
        if (down) throw new TypeError("Failed to fetch");
        return { status: 200, body: meBody({ queued: true, battlegroundsQueued: true }) };
      }
      if (call.method === "DELETE" && call.path === "/api/queue") return { status: 200, body: { cancelled: true } };
      if (call.method === "GET" && call.path === "/api/queue/population") return { status: 200, body: POPULATION };
      if (call.method === "POST" && call.path === "/api/presence") return { status: 204 };
      return undefined;
    });
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    signIn("tok-queue-down");

    for (const mode of ["bo1", "battlegrounds"] as const) {
      rememberQueued(mode);
      at(mode === "battlegrounds" ? paths.shop : paths.collection);
      render(<App />);
      const banner = await screen.findByTestId(menuShellTestid.queue, undefined, SLOW);
      await settle({ advance: 0 });
      expect(screen.queryByTestId(menuShellTestid.queueUnreachable)).toBeNull();

      act(() => {
        down = true;
      });
      for (let round = 1; round < LOBBY_UNREACHABLE_AFTER_READS; round += 1) {
        await settle({ advance: FOLLOW_MS });
        expect(screen.queryByTestId(menuShellTestid.queueUnreachable)).toBeNull();
      }
      const reads = server.to("GET", "/api/auth/me").length;
      await settle({ advance: FOLLOW_MS });
      // The same ticks, only counted: one account read per SERIES_POLL_SECONDS.
      expect(server.to("GET", "/api/auth/me")).toHaveLength(reads + 1);
      const notice = screen.getByTestId(menuShellTestid.queueUnreachable);
      expect(notice).toHaveTextContent(NOTICE);
      expect(notice).toHaveAttribute("role", "status");
      expect(banner).toHaveTextContent(
        mode === "battlegrounds" ? "Looking for Battlegrounds players…" : "Looking for a Best of 1 opponent…",
      );
      expect(within(banner).getByTestId(menuShellTestid.queueClock)).toBeInTheDocument();

      // The first read the server answers takes it away again.
      act(() => {
        down = false;
      });
      await settle({ advance: FOLLOW_MS });
      expect(screen.queryByTestId(menuShellTestid.queueUnreachable)).toBeNull();
      expect(screen.getByTestId(menuShellTestid.queue)).toBeInTheDocument();

      cleanup();
      forgetQueued();
    }
  });

  it.each([
    ["en", "Leaving the queue didn't go through.", API_UNREACHABLE_MESSAGE],
    ["zh-CN", "未能退出排队。", "无法连接 JackiOh。请检查网络连接后重试。"],
  ] as const)(
    "R3729001 an unreachable server on Cancel says so in %s and keeps the search",
    async (locale, lead, reason) => {
      signIn("tok-unreachable");
      await setLocale(locale);
      const server = stubServer((call) => {
        if (call.path === "/api/auth/me") return { status: 200, body: meBody({}) };
        if (call.method === "GET" && call.path === "/api/queue/population") return { status: 200, body: POPULATION };
        if (call.method === "DELETE" && call.path === "/api/queue") throw new TypeError("Failed to fetch");
        return undefined;
      });
      rememberQueued("bo1");
      render(
        <MenuShell path={paths.collection}>
          <StatusRow />
        </MenuShell>,
      );
      const banner = await screen.findByTestId(menuShellTestid.queue, undefined, SLOW);
      fireEvent.click(within(banner).getByTestId(menuShellTestid.queueLeave));
      const failed = await screen.findByTestId(menuShellTestid.queueFailed, undefined, SLOW);
      expect(failed).toHaveTextContent(lead);
      expect(failed).toHaveTextContent(reason);
      expect(server.to("DELETE", "/api/queue")).toHaveLength(1);
      expect(screen.getByTestId(menuShellTestid.queue)).toBeInTheDocument();
      expect(readQueued()).toBe("bo1");
    },
    TEST_MS,
  );

  it("R3729001 the failure line clears on the next press, and a successful retry leaves the search", async () => {
    signIn("tok-retry");
    const held: { release: ((reply: Reply) => void) | null } = { release: null };
    const server = stubServer((call) => {
      if (call.path === "/api/auth/me") return { status: 200, body: meBody({}) };
      if (call.method === "GET" && call.path === "/api/queue/population") return { status: 200, body: POPULATION };
      if (call.method === "DELETE" && call.path === "/api/queue") {
        // The first press is refused; the second is held until the test releases it.
        if (server.to("DELETE", "/api/queue").length === 1) return refusal(409, "busy", "Not now.");
        return new Promise<Reply>((resolve) => {
          held.release = resolve;
        });
      }
      return undefined;
    });
    rememberQueued("bo1");
    render(
      <MenuShell path={paths.landing}>
        <StatusRow />
      </MenuShell>,
    );
    const banner = await screen.findByTestId(menuShellTestid.queue, undefined, SLOW);
    fireEvent.click(within(banner).getByTestId(menuShellTestid.queueLeave));
    await screen.findByTestId(menuShellTestid.queueFailed, undefined, SLOW);

    fireEvent.click(within(banner).getByTestId(menuShellTestid.queueLeave));
    await waitFor(() => {
      expect(server.to("DELETE", "/api/queue")).toHaveLength(2);
    }, SLOW);
    // The old line is gone while the retry is still in flight: the press cleared it.
    expect(screen.getByTestId(menuShellTestid.queue)).toBeInTheDocument();
    expect(screen.queryByTestId(menuShellTestid.queueFailed)).toBeNull();
    act(() => {
      held.release?.({ status: 200, body: { cancelled: true } });
    });
    await waitFor(() => {
      expect(screen.queryByTestId(menuShellTestid.queue)).toBeNull();
    }, SLOW);
    expect(screen.queryByTestId(menuShellTestid.queueFailed)).toBeNull();
    expect(server.to("DELETE", "/api/queue")).toHaveLength(2);
    expect(readQueued()).toBeNull();
  });

  it("R3729001 the clock reads the time waited in m:ss, floored, never below zero", () => {
    expect(queueClock(0)).toBe("0:00");
    expect(queueClock(999)).toBe("0:00");
    expect(queueClock(1_000)).toBe("0:01");
    expect(queueClock(59_999)).toBe("0:59");
    expect(queueClock(65_000)).toBe("1:05");
    expect(queueClock(3_725_000)).toBe("62:05");
    expect(queueClock(-4_000)).toBe("0:00");
  });

  it("#6844 the clock writes its minutes and padded seconds in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      expect(queueClock(65_000)).toBe(`${arabicDigits(1)}:${arabicDigits("05")}`);
      expect(queueClock(0)).toBe(`${arabicDigits(0)}:${arabicDigits("00")}`);
      expect(queueClock(3_725_000)).toBe(`${arabicDigits(62)}:${arabicDigits("05")}`);
    } finally {
      restore();
    }
  });

  async function advance(ms: number): Promise<void> {
    await act(async () => {
      vi.advanceTimersByTime(ms);
      for (let i = 0; i < 10; i += 1) await Promise.resolve();
    });
  }

  it("R3729001 the clock counts from when the tab queued and advances every tick", async () => {
    vi.useFakeTimers();
    vi.setSystemTime(1_800_000_000_000);
    serveQueue();
    // Queued 65 seconds ago, as a tab that came back would find it.
    rememberQueued("bo1", Date.now() - 65_000);
    render(<QueueBanner mode="bo1" token="tok-clock" />);
    await advance(0);
    const clock = screen.getByTestId(menuShellTestid.queueClock);
    expect(clock).toHaveTextContent("1:05");
    await advance(QUEUE_CLOCK_TICK_MS);
    expect(clock).toHaveTextContent("1:06");
    await advance(QUEUE_CLOCK_TICK_MS * 4);
    expect(clock).toHaveTextContent("1:10");
    await advance(QUEUE_CLOCK_TICK_MS * 55);
    expect(clock).toHaveTextContent("2:05");
    // The 45 seconds the server counted for Best of 1 arrived with the first read.
    expect(screen.getByTestId(menuShellTestid.queueWait)).toHaveTextContent("Usually under 45 s");
  });

  it("R3729001 a hidden tab's clock stands still and shows the caught-up time at once on show", async () => {
    vi.useFakeTimers();
    vi.setSystemTime(1_800_000_000_000);
    serveQueue();
    // Queued 65 seconds ago: the clock reads 1:05, ticking on.
    rememberQueued("bo1", Date.now() - 65_000);
    render(<QueueBanner mode="bo1" token="tok-hidden-clock" />);
    await advance(0);
    const clock = screen.getByTestId(menuShellTestid.queueClock);
    expect(clock).toHaveTextContent("1:05");
    act(() => {
      setVisibility("hidden");
    });
    await advance(3 * QUEUE_CLOCK_TICK_MS);
    expect(clock).toHaveTextContent("1:05");
    act(() => {
      setVisibility("visible");
    });
    // R3205000: the wake draws at once what continuous ticking would show, from `Date.now()`.
    expect(clock).toHaveTextContent("1:08");
    await advance(QUEUE_CLOCK_TICK_MS);
    expect(clock).toHaveTextContent("1:09");
  });

  it("R3729001 with no moment kept the clock counts from when the banner first showed", async () => {
    vi.useFakeTimers();
    vi.setSystemTime(1_800_000_000_000);
    serveQueue();
    rememberQueued("bo1");
    window.sessionStorage.removeItem("jackioh.play.queuedSince");
    render(<QueueBanner mode="bo1" token="tok-fallback" />);
    await advance(0);
    const clock = screen.getByTestId(menuShellTestid.queueClock);
    expect(clock).toHaveTextContent("0:00");
    await advance(QUEUE_CLOCK_TICK_MS * 3);
    expect(clock).toHaveTextContent("0:03");
  });

  it("R3729001 the expected wait is read again while the banner is up, at the population's own pace", async () => {
    vi.useFakeTimers();
    vi.setSystemTime(1_800_000_000_000);
    const server = serveQueue();
    rememberQueued("bo1");
    render(<QueueBanner mode="bo1" token="tok-poll" />);
    await advance(0);
    expect(server.to("GET", "/api/queue/population")).toHaveLength(1);
    await advance(QUEUE_POPULATION_POLL_SECONDS * 1000);
    expect(server.to("GET", "/api/queue/population")).toHaveLength(2);
    await advance(QUEUE_POPULATION_POLL_SECONDS * 1000);
    expect(server.to("GET", "/api/queue/population")).toHaveLength(3);
  });

  it("R6371000 a format pick is a badge on the banner, a Random pick reads Random format, All sets and other modes none", () => {
    serveQueue();
    rememberQueued("random", Date.now(), "core");
    const { unmount } = render(<QueueBanner mode="random" token="tok-format" />);
    expect(screen.getByTestId(menuShellTestid.queueFormat)).toHaveTextContent("Core");
    expect(screen.getByTestId(menuShellTestid.queue)).toHaveAttribute("data-format", "core");
    unmount();

    rememberQueued("random", Date.now(), "random");
    const drawn = render(<QueueBanner mode="random" token="tok-format" />);
    expect(screen.getByTestId(menuShellTestid.queueFormat)).toHaveTextContent("Random format");
    drawn.unmount();

    rememberQueued("random", Date.now());
    const all = render(<QueueBanner mode="random" token="tok-format" />);
    expect(screen.queryByTestId(menuShellTestid.queueFormat)).toBeNull();
    all.unmount();

    // A format kept from an All random ticket is never read as another mode's.
    rememberQueued("bo1", Date.now(), "core");
    render(<QueueBanner mode="bo1" token="tok-format" />);
    expect(screen.queryByTestId(menuShellTestid.queueFormat)).toBeNull();
    forgetQueued();
    expect(window.sessionStorage.getItem(QUEUE_FORMAT_KEY)).toBeNull();
  });
});

describe("R3728001 the friends drawer beside the screen", () => {
  it("R3728001 over 1024 px the screen's column makes room for the drawer, whose scrim is clear there", () => {
    const css = sheet("shell/menu-shell.css");
    const wide = css.indexOf(`@media ${over("tablet")} {`);
    expect(block(css, "body:has(.dialog-scrim[data-drawer]) .menu-shell:not([data-board]) > .menu-shell__main", wide)).toContain(
      "margin-right: var(--shell-drawer-w);",
    );
    const dialog = sheet("game/dialog.css");
    expect(block(dialog, ".dialog-scrim[data-drawer]", dialog.indexOf(`@media ${over("tablet")} {`))).toContain("background: transparent;");
    expect(block(dialog, ".dialog-scrim[data-drawer] > .dialog")).toContain("width: min(var(--shell-drawer-w), 100%);");
    expect(block(dialog, ".dialog-scrim[data-drawer] > .dialog", dialog.indexOf(`@media ${upTo("phone")} {`, dialog.indexOf("[data-drawer]")))).toContain(
      "width: 100%;",
    );
    // The panel is the shell's: no drawer opens from the top bar or a board.
    expect(friendsTestid.panel).toBe("friends-panel");
  });
});

describe("R8892000 the shell's place in the settings account sync", () => {
  const SETTINGS = "/api/settings";

  function serveSettings(): StubServer {
    return stubServer((call) => {
      if (call.path === "/api/auth/me") return { status: 200, body: meBody() };
      if (call.path === SETTINGS) return { status: 200, body: { settings: { groups: {} } } };
      if (call.method === "POST" && call.path === "/api/presence") return { status: 204 };
      return undefined;
    });
  }

  function sentGroups(server: StubServer): string[] {
    return server.to("PUT", SETTINGS).map((call) => Object.keys((call.body as { groups: object }).groups).join());
  }

  beforeEach(() => {
    __resetSettingsSyncForTests();
    resetAudioSettingsForTests();
  });

  afterEach(() => {
    cleanup();
    vi.useRealTimers();
    __resetSettingsSyncForTests();
    resetAudioSettingsForTests();
  });

  it(
    "R8892000 a setting changed on a signed-in player's public screen is sent",
    async () => {
      signIn("tok-public");
      const server = serveSettings();
      at(paths.dungeonStats);
      render(<App />);
      await waitFor(() => expect(server.to("GET", SETTINGS)).toHaveLength(1), SLOW);

      act(() => {
        writeAudioSettings({ master: 0.2 });
      });

      await waitFor(() => expect(sentGroups(server)).toEqual(["audio"]), SLOW);
      expect(server.to("GET", SETTINGS)).toHaveLength(1);
    },
    TEST_MS,
  );

  it(
    "R8892000 moving between two menu screens reads the account's settings once",
    async () => {
      signIn("tok-moving");
      const server = serveSettings();
      at(paths.stats);
      render(<App />);
      await waitFor(() => expect(server.to("GET", SETTINGS)).toHaveLength(1), SLOW);

      for (const path of [paths.dungeonStats, paths.stats, paths.dungeonStats]) {
        act(() => {
          navigate(path);
        });
      }
      act(() => {
        writeAudioSettings({ master: 0.2 });
      });

      await waitFor(() => expect(sentGroups(server)).toEqual(["audio"]), SLOW);
      expect(server.to("GET", SETTINGS)).toHaveLength(1);
    },
    TEST_MS,
  );

  it(
    "R8892000 a sign-in inside the page is seen by the shell's sync",
    async () => {
      const server = serveSettings();
      at(paths.stats);
      render(<App />);

      signIn("tok-later");
      act(() => {
        navigate(paths.dungeonStats);
      });
      await waitFor(() => expect(server.to("GET", SETTINGS)).toHaveLength(1), SLOW);
      act(() => {
        writeAudioSettings({ master: 0.2 });
      });

      await waitFor(() => expect(sentGroups(server)).toEqual(["audio"]), SLOW);
    },
    TEST_MS,
  );

  it(
    "R8892000 signing in over another session in the page moves the shell's sync to the new one",
    async () => {
      signIn("tok-first");
      const server = stubServer((call) => {
        const profile = { id: call.headers["authorization"] ?? "nobody", status: "active" as const };
        if (call.path === "/api/auth/me") return { status: 200, body: meBody({ profile }) };
        if (call.path === SETTINGS) return { status: 200, body: { settings: { groups: {} } } };
        if (call.method === "POST" && call.path === "/api/presence") return { status: 204 };
        return undefined;
      });
      const bearers = (method: string): (string | undefined)[] =>
        server.to(method, SETTINGS).map((call) => call.headers["authorization"]);
      at(paths.stats);
      render(<App />);
      await waitFor(() => expect(bearers("GET")).toEqual(["Bearer tok-first"]), SLOW);

      // As `/login` does: the new session is stored over the old one, and the page moves on without a reload.
      signIn("tok-second");
      act(() => {
        navigate(paths.dungeonStats);
      });
      await waitFor(() => expect(bearers("GET")).toEqual(["Bearer tok-first", "Bearer tok-second"]), SLOW);
      act(() => {
        writeAudioSettings({ master: 0.2 });
      });

      await waitFor(() => expect(bearers("PUT")).toEqual(["Bearer tok-second"]), SLOW);
    },
    TEST_MS,
  );

  it(
    "R8892000 signed out, a change is timed on the device and nothing is requested from /api/settings",
    async () => {
      vi.useFakeTimers();
      const server = serveSettings();
      at(paths.dungeonStats);
      render(<App />);

      act(() => {
        writeAudioSettings({ master: 0.2 });
      });
      await act(() => vi.advanceTimersByTimeAsync(SETTINGS_SYNC_DEBOUNCE_MS * 2));

      expect(Object.keys(JSON.parse(window.localStorage.getItem(SETTINGS_SYNC_STORAGE_KEY) ?? "{}") as object)).toEqual(["audio"]);
      expect(server.calls.filter((call) => call.path === SETTINGS)).toEqual([]);
    },
    TEST_MS,
  );
});

describe("R9562000 a queue wait keeps the phone's screen on", () => {
  it(
    "R9562000 a remembered queue holds one lock on a menu, on /play and on a board path, and Cancel releases it with no new ask",
    async () => {
      const lock = stubWakeLock();
      onTestFinished(restoreWakeLock);
      signIn("tok-awake");
      serve();
      rememberQueued("bo1");
      at(paths.collection);
      render(<App />);
      await screen.findByTestId(menuShellTestid.queue, undefined, SLOW);
      expect(lock.requests()).toBe(1);
      expect(lock.live()).toBe(1);

      // A daily game's board has no shell; the queue still follows the player there.
      for (const path of [paths.play, paths.dailyGame("dg-1"), paths.collection]) {
        act(() => {
          navigate(path);
        });
        await settle();
        expect(screen.queryByTestId(menuShellTestid.root) === null, path).toBe(!menuShellOn(path));
        expect(lock.requests(), path).toBe(1);
        expect(lock.live(), path).toBe(1);
      }
      expect(menuShellOn(paths.dailyGame("dg-1"))).toBe(false);
      const again = await screen.findByTestId(menuShellTestid.queue, undefined, SLOW);
      fireEvent.click(within(again).getByTestId(menuShellTestid.queueLeave));
      await waitFor(() => {
        expect(screen.queryByTestId(menuShellTestid.queue)).toBeNull();
      });
      await settle();
      expect(lock.live()).toBe(0);
      expect(lock.requests()).toBe(1);
    },
    TEST_MS,
  );

  it("R9562000 with no queue, or signed out, the app asks for nothing", async () => {
    const lock = stubWakeLock();
    onTestFinished(restoreWakeLock);
    serve();
    signIn("tok-awake");
    at(paths.collection);
    render(<App />);
    await settle();
    expect(lock.requests()).toBe(0);
    cleanup();

    window.localStorage.clear();
    rememberQueued("bo1");
    at(paths.collection);
    render(<App />);
    await settle();
    expect(lock.requests()).toBe(0);
  });
});

describe("R9600000 the language offer's place", () => {
  /** A screen that draws the shell's status row and nothing else. */
  function Status(): ReactElement {
    return <div>{useMenuShell()?.status}</div>;
  }

  /** An offer held for this page: an English browser on a connection from China. */
  async function holdAnOffer(live: Parameters<typeof meBody>[0] = {}): Promise<void> {
    resetLocaleForTests();
    resetLanguageOfferForTests();
    vi.spyOn(window.navigator, "languages", "get").mockReturnValue(["en-US"]);
    stubServer((call) => {
      if (call.path === COUNTRY_PATH) return { status: 200, body: { country: "CN" } };
      if (call.path === "/api/auth/me") return { status: 200, body: meBody(live) };
      if (call.method === "POST" && call.path === "/api/presence") return { status: 204 };
      return undefined;
    });
    await initLocale();
    await askForLanguageOffer();
  }

  afterEach(() => {
    resetLanguageOfferForTests();
    resetLocaleForTests();
  });

  it(
    "R9600000 the offer sits in Home's status row, and on no other screen",
    async () => {
      await holdAnOffer();
      at(paths.landing);
      render(<App />);
      const onHome = await screen.findByTestId(languageOfferTestid.row, undefined, SLOW);
      expect(onHome.closest(".landing-banners")).not.toBeNull();
      cleanup();

      const view = render(<MenuShell path={paths.landing}><Status /></MenuShell>);
      expect(screen.getByTestId(languageOfferTestid.row)).toBeInTheDocument();
      for (const other of [paths.collection, paths.play, paths.shop, paths.account, paths.privacy, paths.replays, paths.practice, paths.lobby("ABC123")]) {
        view.rerender(<MenuShell path={other}><Status /></MenuShell>);
        expect(screen.queryByTestId(languageOfferTestid.row), other).toBeNull();
      }
    },
    TEST_MS,
  );

  it(
    "R9600000 the offer gives way to a live game and a queue search, and never shows over a board",
    async () => {
      await holdAnOffer();
      rememberQueued("bo1");
      signIn("tok-offer");
      at(paths.landing);
      render(<App />);
      expect(await screen.findByTestId(menuShellTestid.queue, undefined, SLOW)).toBeInTheDocument();
      expect(screen.queryByTestId(languageOfferTestid.row)).toBeNull();
      cleanup();
      forgetQueued();

      await holdAnOffer({ currentMatchId: "m-7" });
      clearReadCache();
      at(paths.landing);
      render(<App />);
      expect(await screen.findByTestId(gameBannerTestid.live, undefined, SLOW)).toBeInTheDocument();
      expect(screen.queryByTestId(languageOfferTestid.row)).toBeNull();
      cleanup();

      await holdAnOffer();
      window.localStorage.clear();
      clearReadCache();
      function Mark(): null {
        useMarkBoardShown();
        return null;
      }
      function Screen({ board }: { board: boolean }): ReactElement {
        return (
          <div>
            <Status />
            {board ? <Mark /> : null}
          </div>
        );
      }
      const shell = (board: boolean): ReactElement => (
        <MenuShell path={paths.landing}>
          <Screen board={board} />
        </MenuShell>
      );
      const view = render(shell(false));
      expect(screen.getByTestId(languageOfferTestid.row)).toBeInTheDocument();
      view.rerender(shell(true));
      expect(screen.queryByTestId(languageOfferTestid.row)).toBeNull();
    },
    TEST_MS,
  );
});
