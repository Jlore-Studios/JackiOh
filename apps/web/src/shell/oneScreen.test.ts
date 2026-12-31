// R1581000 (#9177): every menu is one screen, so a tavern menu's root takes `one-screen` and draws a
// `one-screen__body` that scrolls. e2e spec 46 measures that, but only in the daily run, which is how the menus
// added after the rule were missed. This reads the source on every pull request. A root that is not a one-screen
// menu is listed below with its reason.

import { readFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { files } from "../test/sourceFiles.ts";

const SRC = join(dirname(fileURLToPath(import.meta.url)), "..");

const EXCEPTIONS: Readonly<Record<string, string>> = {
  "shell/Loading.tsx": "a wait, a few lines tall",
  "auth/GuestScreen.tsx": "a prompt, a few lines tall",
  "auth/ConsentPrompt.tsx": "a prompt, a few lines tall",
  "auth/UsernamePrompt.tsx": "a prompt, a few lines tall",
  "game/deckbuilder/WorkshopFrame.tsx": "sized by deckbuilder.css and workshop.css",
  "routes/collection.tsx": "its tabs' panels scroll, by collection.css",
  "together/TogetherRoute.tsx": "its tabs' panels scroll, by together.css",
  "practice/FightStages.tsx": "a fight's setup and failure stages, a few lines tall",
  "routes/almanac.tsx": "sized by routes/almanac.css",
  "routes/reset-password.tsx": "sized by auth/tavern.css's auth screens",
  "routes/invite.tsx": "sized by auth/code-field.css",
  "routes/play.tsx": "sized by routes/lobby.css; the private lobby's page scrolls under its sticky answers",
  "routes/privacy.tsx": "a legal page",
  "routes/terms.tsx": "a legal page",
  "routes/copyright.tsx": "a legal page",
  "routes/purchases.tsx": "a legal page",
  "bots/DevelopersPage.tsx": "a developer page",
  "shell/StaticPageText.tsx": "a page of text to read, as the legal pages are, when the engine did not load (R10434000)",
  "routes/DevButton.tsx": "an overlay over a screen",
  "routes/EasterEggs.tsx": "an overlay over a screen",
  "settings/EmotesPanel.tsx": "a tab of the settings panel, an overlay over a screen",
};

/** Each class list in a file that names a tavern shell. */
function tavernRoots(code: string): string[][] {
  return [...code.matchAll(/["`]([^"`\n]*\bapp-shell\b[^"`\n]*)["`]/gu)]
    .map((match) => (match[1] ?? "").split(/\s+/u))
    .filter((classes) => classes.includes("app-shell") && classes.includes("tavern"));
}

/** Whether a root of the file is not a one-screen menu. */
function fails(code: string): boolean {
  return tavernRoots(code).some(
    (classes) =>
      !classes.includes("one-screen") ||
      // The practice setup's stage beside a board has no list of its own.
      (!classes.includes("practice--lobby") && !code.includes("one-screen__body")),
  );
}

const sources = files(SRC, ".tsx", { excludeTests: true }).map((path) => ({
  name: relative(SRC, path).replaceAll("\\", "/"),
  code: readFileSync(path, "utf8"),
}));

describe("every menu is one screen", () => {
  it("R1581000 every tavern menu's root is one screen with a scrolling region, or is listed with its reason", () => {
    const failing = sources.filter(({ code }) => fails(code)).map(({ name }) => name);
    expect(failing.filter((name) => EXCEPTIONS[name] === undefined), "a menu that is not one screen").toEqual([]);
    expect(Object.keys(EXCEPTIONS).filter((name) => !failing.includes(name)), "an exception no longer needed").toEqual([]);
  });

  it("R1581000 the dungeon's card pool is no scroller of its own", () => {
    const css = readFileSync(join(SRC, "dungeon/dungeon.css"), "utf8");
    const rule = /^\.dungeon-browser \.db-pool \{([^}]*)\}/mu.exec(css)?.[1] ?? "";
    expect(rule).toMatch(/\boverflow:\s*visible;/u);
    expect(rule).toMatch(/\boverscroll-behavior:\s*auto;/u);
  });

  it("R1581000 the dungeon's cost filters take two rows on a phone, so the screen's region clips none", () => {
    const css = readFileSync(join(SRC, "dungeon/dungeon.css"), "utf8");
    const rule = /^ {2}\.dungeon-browser \.db-filter-row--cost \.db-chip-group \{([^}]*)\}/mu.exec(css)?.[1] ?? "";
    expect(rule).toMatch(/\bgrid-template-columns:\s*repeat\(4,/u);
  });
});
