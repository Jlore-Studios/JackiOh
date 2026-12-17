// #7144: every viewport-sized game sheet pairs its `vh` cap with a `dvh` twin. On a phone the
// browser's chrome slides in and out, so a sheet measured against the full screen (`vh`) can end up
// taller than what is visible; the twin line (the old unit first as the fallback, the visible
// viewport second) keeps it inside what the player sees, as the board shell and most other sheets
// already do. Upkeep: one row per viewport-sized rule — a future cap adds its row here, and a row
// whose site lost its cap fails until the row goes too.

import { describe, expect, it } from "vitest";

import { closingBrace, rulePairs } from "../test/cssSheet.ts";
import { readSheet } from "../test/setup.ts";

type TwinRow = {
  /** Sheet under `apps/web/src/`, e.g. `"src/game/prompt.css"`. */
  file: string;
  /** The rule's own selector, exactly as the sheet writes it. */
  selector: string;
  /** Only height caps pair; widths, fonts, transforms and card heights keep the stable unit. */
  property: "height" | "max-height" | "min-height";
  /** The old-unit value the sheet already holds. */
  vh: string;
  /** The twin line this issue adds directly after it. */
  dvh: string;
};

const ROWS: readonly TwinRow[] = [
  { file: "src/game/prompt.css", selector: ".prompt", property: "max-height", vh: "min(80vh, 640px)", dvh: "min(80dvh, 640px)" },
  { file: "src/game/prompt.css", selector: ".prompt", property: "max-height", vh: "85vh", dvh: "85dvh" },
  {
    file: "src/game/prompt.css",
    selector: '.game[data-replay="true"] .prompt[data-read-only]',
    property: "max-height",
    vh: "min(55vh, 520px)",
    dvh: "min(55dvh, 520px)",
  },
  { file: "src/game/market.css", selector: ".prompt.market", property: "max-height", vh: "85vh", dvh: "85dvh" },
  { file: "src/game/market.css", selector: ".marketplace-panel", property: "max-height", vh: "70vh", dvh: "70dvh" },
  {
    file: "src/game/craft/craft.css",
    selector: ".prompt.craft-editor",
    property: "max-height",
    vh: "min(92vh, 860px)",
    dvh: "min(92dvh, 860px)",
  },
  {
    file: "src/game/craft/craft.css",
    selector: '.prompt.craft-editor[data-layout="sheet"]',
    property: "max-height",
    vh: "92vh",
    dvh: "92dvh",
  },
  { file: "src/game/modifierList.css", selector: ".modifier-list__panel", property: "max-height", vh: "60vh", dvh: "60dvh" },
  { file: "src/game/board.css", selector: ".match-menu", property: "max-height", vh: "min(50vh, 320px)", dvh: "min(50dvh, 320px)" },
  { file: "src/game/reveal.css", selector: ".their-hand__cards", property: "max-height", vh: "42vh", dvh: "42dvh" },
  {
    file: "src/game/deckbuilder/workshop.css",
    selector: ".ws-cosmetics-panel.ws-versions-panel",
    property: "max-height",
    vh: "min(60vh, 420px)",
    dvh: "min(60dvh, 420px)",
  },
  { file: "src/game/deckbuilder/deckbuilder.css", selector: ".db-deck-list", property: "max-height", vh: "52vh", dvh: "52dvh" },
  { file: "src/game/deckbuilder/deckbuilder.css", selector: ".db-deck-list", property: "max-height", vh: "36vh", dvh: "36dvh" },
  {
    file: "src/together/together.css",
    selector: ".dialog.chat-panel",
    property: "height",
    vh: "min(480px, calc(100vh - 32px))",
    dvh: "min(480px, calc(100dvh - 32px))",
  },
  { file: "src/together/together.css", selector: ".dialog.friends-panel", property: "max-height", vh: "70vh", dvh: "70dvh" },
  {
    file: "src/dungeon/stats/dungeon-stats.css",
    selector: ".dialog.dungeon-stats__dialog",
    property: "max-height",
    vh: "calc(100vh - 32px)",
    dvh: "calc(100dvh - 32px)",
  },
  { file: "src/dungeon/map/run.css", selector: ".dungeon-run-map__scroll", property: "max-height", vh: "70vh", dvh: "70dvh" },
  { file: "src/dungeon/fight/fight.css", selector: ".artifact-tray__list", property: "max-height", vh: "50vh", dvh: "50dvh" },
  { file: "src/practice/sandbox.css", selector: ".sandbox-panel", property: "max-height", vh: "60vh", dvh: "60dvh" },
  { file: "src/cards/inspect/inspect.css", selector: ".inspect-face", property: "max-height", vh: "80vh", dvh: "80dvh" },
  {
    file: "src/cards/inspect/inspect.css",
    selector: ".inspect-hover .inspect-glossary",
    property: "max-height",
    vh: "80vh",
    dvh: "80dvh",
  },
  {
    file: "src/cards/inspect/inspect.css",
    selector: ".inspect-hover .inspect-side",
    property: "max-height",
    vh: "80vh",
    dvh: "80dvh",
  },
  {
    file: "src/cards/inspect/inspect.css",
    selector: ".inspect-hover .inspect-extended",
    property: "max-height",
    vh: "80vh",
    dvh: "80dvh",
  },
  {
    file: "src/cards/inspect/inspect.css",
    selector: ".inspect-hover .inspect-refs",
    property: "max-height",
    vh: "80vh",
    dvh: "80dvh",
  },
  {
    file: "src/fx/fx.css",
    selector: '.fx-rays[data-tone="holy"]',
    property: "height",
    vh: "min(max(240px, calc(var(--fx-h, 0px) * 3)), 100vh)",
    dvh: "min(max(240px, calc(var(--fx-h, 0px) * 3)), 100dvh)",
  },
];

function escapeRegExp(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

/** The sheet's comment-free text, as `MenuShell.test.tsx` reads its sheets. */
function sheet(file: string): string {
  return readSheet(file).replace(/\/\*[\s\S]*?\*\//g, " ");
}

/** Every innermost rule body written for exactly `selector` (comma lists split, media flattened). */
function bodiesFor(css: string, selector: string): string[] {
  const out: string[] = [];
  for (const [raw, body] of rulePairs(css)) {
    if (raw.split(",").map((part) => part.trim()).includes(selector)) out.push(body);
  }
  return out;
}

function collapseSpaces(value: string): string {
  return value.replace(/\s+/g, " ").trim();
}

/** A rule body's values for one property, in order, so a twin must come right after its `vh` line. */
function declValues(body: string, property: string): string[] {
  const found = new RegExp(`(?<![\\w-])${escapeRegExp(property)}\\s*:\\s*([^;]+);`, "g");
  return [...body.matchAll(found)].map((match) => collapseSpaces(match[1] ?? ""));
}

/** A bare `vh` length: `80vh` but not the `vh` inside `80dvh`. */
const BARE_VH = /(?<!d)vh/;

/**
 * The tutorial's older form: instead of a twin line, an `@supports (height: 100dvh)` block overrides
 * the same selector and property with a `dvh` value. Accepted wherever a twin is.
 */
function supportsTwin(css: string, selector: string, property: string): boolean {
  const twin = new RegExp(`${escapeRegExp(property)}\\s*:[^;]*dvh[^;]*;`);
  let at = 0;
  for (;;) {
    const found = css.indexOf("@supports", at);
    if (found === -1) return false;
    const open = css.indexOf("{", found);
    if (open === -1) return false;
    const close = closingBrace(css, open);
    const body = css.slice(open + 1, close);
    if (body.includes("100dvh") && body.includes(selector) && twin.test(body)) return true;
    at = close + 1;
  }
}

describe("#7144 viewport twins", () => {
  it("every scoped sheet pairs its vh cap with a dvh twin on the next declaration", () => {
    for (const row of ROWS) {
      const css = sheet(row.file);
      const bodies = bodiesFor(css, row.selector).filter((body) =>
        declValues(body, row.property).some((value) => value === collapseSpaces(row.vh)),
      );
      expect(bodies.length, `${row.file} ${row.selector} still holds ${row.property}: ${row.vh}`).toBeGreaterThan(0);
      for (const body of bodies) {
        const values = declValues(body, row.property);
        let paired = true;
        for (let i = 0; i < values.length; i += 1) {
          if (BARE_VH.test(values[i] ?? "")) {
            const next = values[i + 1];
            if (next === undefined || !next.includes("dvh")) paired = false;
          }
        }
        if (!paired && !supportsTwin(css, row.selector, row.property)) {
          expect(
            body,
            `${row.file} ${row.selector} gains ${row.property}: ${row.dvh}; directly after ${row.property}: ${row.vh};`,
          ).toBe("");
        }
      }
    }
  });

  it("the table covers every site: one row per viewport-sized rule", () => {
    // A dropped row must fail loudly rather than silently narrow the cover.
    expect(ROWS).toHaveLength(25);
    const perFile = new Map<string, number>();
    for (const row of ROWS) perFile.set(row.file, (perFile.get(row.file) ?? 0) + 1);
    expect([...perFile.entries()].sort()).toEqual(
      [
        ["src/cards/inspect/inspect.css", 5],
        ["src/dungeon/fight/fight.css", 1],
        ["src/dungeon/map/run.css", 1],
        ["src/dungeon/stats/dungeon-stats.css", 1],
        ["src/fx/fx.css", 1],
        ["src/game/board.css", 1],
        ["src/game/craft/craft.css", 2],
        ["src/game/deckbuilder/deckbuilder.css", 2],
        ["src/game/deckbuilder/workshop.css", 1],
        ["src/game/market.css", 2],
        ["src/game/modifierList.css", 1],
        ["src/game/prompt.css", 3],
        ["src/game/reveal.css", 1],
        ["src/practice/sandbox.css", 1],
        ["src/together/together.css", 2],
      ].sort(),
    );
  });
});
