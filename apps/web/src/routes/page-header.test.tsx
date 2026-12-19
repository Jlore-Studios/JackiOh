// R7326000 (#7326): every menu screen has one page header, BackLink's bar (routes/nav.tsx), in one order. jsdom
// ignores the cascade, so the sheets are read here and e2e spec 46 measures the drawn bar. R7362000 amends its phone title.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { BOT_API_LIVE } from "@jackioh/server-config";

import { over } from "../breakpoints.ts";
import { forgetQueued } from "../net/liveGame.ts";
import { paths } from "../net/navigate.ts";
import { clearReadCache } from "../net/readCache.ts";
import { forgetRoomLink } from "../net/roomLink.ts";
import { SHELL_DESTINATIONS, menuShellOn } from "../shell/MenuShell.tsx";
import { menuShellTestid } from "../shell/testids.ts";
import { at, meBody, signIn, stubServer } from "../test/stubServer.ts";
import { navTestid } from "./nav.tsx";

const { App, resetUsernamePromptForTests } = await import("../main.tsx");

const SRC = join(dirname(fileURLToPath(import.meta.url)), "..");
const sheet = (file: string): string => readFileSync(join(SRC, file), "utf8").replace(/\/\*[\s\S]*?\*\//g, " ");

function block(css: string, selector: string, from = 0): string {
  const start = css.indexOf(`${selector} {`, from);
  expect(start, selector).toBeGreaterThanOrEqual(0);
  return css.slice(css.indexOf("{", start) + 1, css.indexOf("}", start));
}

/** The screens whose bar is not BackLink's: Home's corner (routes/landing.tsx). */
const OWN_CORNER: readonly string[] = [paths.landing];

/** Left out of the walk, which the Almanac's catalog would slow; almanac.test.tsx checks its bar (R630). */
const WALK_SKIPS: Readonly<Record<string, string>> = {
  almanac: "the Almanac's catalog",
  almanacCard: "the Almanac's catalog",
  // #7863: the 404 while the Bot API is off; bots.test.tsx draws each page with `live`.
  ...(BOT_API_LIVE ? {} : { accountBots: "off while BOT_API_LIVE is false", arena: "off while BOT_API_LIVE is false" }),
};

const HEADER_MS = 8_000;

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

function serve(): void {
  stubServer((call) => {
    if (call.path === "/api/auth/me") return { status: 200, body: meBody() };
    if (call.method === "POST" && call.path === "/api/presence") return { status: 204 };
    return undefined;
  });
}

/** Every path the shell holds, with one argument for each that takes one. */
function menuPaths(): { name: string; path: string }[] {
  return Object.entries(paths)
    .map(([name, value]) => ({ name, path: typeof value === "function" ? value("cards") : value }))
    .filter(({ path }) => menuShellOn(path.split("?")[0] ?? path));
}

describe("R7326000 one page header on every menu screen", () => {
  it(
    "R7326000 every menu screen draws the page header, Back first unless the shell's navigation holds the screen",
    async () => {
      const walked = menuPaths();
      expect(walked.length).toBeGreaterThan(20);
      expect(walked.map(({ path }) => path)).toContain(paths.practice);
      for (const name of Object.keys(WALK_SKIPS)) expect(Object.keys(paths), name).toContain(name);
      expect(SHELL_DESTINATIONS.some((path) => path === paths.almanac)).toBe(false);
      for (const { name, path } of walked) {
        if (OWN_CORNER.includes(path) || WALK_SKIPS[name] !== undefined) continue;
        signIn("tok-header");
        serve();
        at(path);
        render(<App />);
        const bar = await screen.findByTestId(navTestid.header, undefined, { timeout: HEADER_MS });
        expect(screen.getByTestId(menuShellTestid.root), name).toContainElement(bar);
        const destination = SHELL_DESTINATIONS.includes(path.split("?")[0] ?? path);
        const back = screen.queryByTestId(navTestid.back);
        if (destination) {
          expect(back, `${name} (${path}) is a destination: no Back`).toBeNull();
          expect(bar.firstElementChild, name).toHaveClass("screen-nav__line");
        } else {
          expect(bar.firstElementChild, `${name} (${path}) starts with Back`).toBe(back);
        }
        // The gear ends the end group on every screen.
        const end = bar.querySelector(".screen-nav__end");
        expect(end?.lastElementChild, name).toBe(screen.getByTestId("settings-open-nav"));
        cleanup();
        window.localStorage.clear();
        clearReadCache();
      }
    },
    60_000,
  );

  it("R7326000 the shell's destinations are Home, Play, Collection, Shop and Friends' page, the navigation's own links", async () => {
    expect(SHELL_DESTINATIONS).toEqual([paths.landing, paths.play, paths.collection, paths.shop, paths.together]);
    serve();
    at(paths.play);
    render(<App />);
    const nav = await screen.findByTestId(menuShellTestid.nav);
    const links = Array.from(nav.querySelectorAll("a[href]")).map((link) => link.getAttribute("href"));
    for (const destination of SHELL_DESTINATIONS) expect(links).toContain(destination);
  });

  it("R7326000 Play and Play together draw no lone wordmark under the header", async () => {
    for (const path of [paths.play, paths.together]) {
      signIn("tok-header");
      serve();
      at(path);
      render(<App />);
      await screen.findByTestId(navTestid.header, undefined, { timeout: HEADER_MS });
      expect(document.querySelector(".brand__word"), path).toBeNull();
      expect(screen.queryByRole("heading", { name: "JackiOh" }), path).toBeNull();
      cleanup();
    }
  });
});

describe("R7326000 the header's sheet", () => {
  it("R7326000 every menu screen's header starts one step down its column, on a window taller than a phone on its side", () => {
    const css = sheet("shell/menu-shell.css");
    const tall = css.indexOf(`@media ${over("short")} {`);
    expect(tall).toBeGreaterThanOrEqual(0);
    const inset = block(
      css,
      ".menu-shell:not([data-board]) > .menu-shell__main > :not(.app-shell) > .app-shell:not(.shell-panel)",
      tall,
    );
    expect(inset).toContain("padding-top: var(--space-6);");
    expect(css.slice(tall, css.indexOf("}", tall))).toContain(
      ".menu-shell:not([data-board]) > .menu-shell__main > .app-shell:not(.shell-panel),",
    );
  });

  it("R7362000 on a phone a bar with no Back keeps its title on the first row where it fits, and wraps it whole under the end group where it does not", () => {
    const css = sheet("routes/top-bar.css");
    const phone = css.indexOf("@media (max-width: 600px) {");
    expect(phone).toBeGreaterThanOrEqual(0);
    expect(block(css, ".screen-nav:has(> .screen-nav__line:first-child)", phone)).toContain("flex-wrap: wrap-reverse;");
    const line = block(css, ".screen-nav > .screen-nav__line:first-child", phone);
    expect(line).toContain("order: 0;");
    expect(line).toContain("flex: 1 0 auto;");
    expect(line).toContain("max-width: 100%;");
    // The status row, first in order, is drawn last.
    expect(block(css, ".screen-nav:has(> .screen-nav__line:first-child) > .screen-nav__status", phone)).toContain(
      "order: -1;",
    );
    // Never ellipsized (a board's rail keeps its own, #3223).
    expect(css).not.toContain(".screen-nav__line:first-child .page-title");
    // A bar with Back keeps R3218000's phone layout: the line on a row of its own.
    expect(block(css, ".screen-nav__line", phone)).toContain("flex: 1 1 100%;");
  });

  it("R7326000 the header's text buttons are one size on every menu screen; a board's rail keeps its own", () => {
    const css = sheet("routes/top-bar.css");
    expect(block(css, ":is(.screen-nav, .landing-corner):not(.board-rail *) .top-bar-button--text")).toContain(
      "font-size: var(--type-lg);",
    );
  });
});
