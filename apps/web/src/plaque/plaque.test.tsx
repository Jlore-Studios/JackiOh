// R9987001: a menu's plaque is one button in one skin, and a menu's words are 14 px at least, its descriptions 16.

import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { parseSheet } from "../test/cssSheet.ts";
import { readSheet as readFrom } from "../test/setup.ts";
import { Plaque } from "./Plaque.tsx";
import { ResetTag, RESET_TAG_TESTID } from "./ResetTag.tsx";

/** The least a menu's word is set at (`--type-md`), and a line that says what something is (`--type-lg`). */
const WORD_MIN_PX = 14;
const LINE_MIN_PX = 16;

/** The menus' own sheets. */
const MENU_SHEETS = [
  "plaque/plaque.css",
  "routes/play-hub.css",
  "puzzles/puzzles.css",
  "assault/assault.css",
  "dungeon/dungeon.css",
  "practice/practice.css",
  "tutorial/tutorial.css",
  "daily/daily.css",
  "together/together.css",
  "tabs/tabs.css",
  "collection/collection.css",
  "settings/settings.css",
] as const;

/** Their smaller words: a game's own furniture, whose room is the board's, and marks that repeat what stands beside them. */
const SMALLER: Readonly<Record<string, readonly string[]>> = {
  "collection/collection.css": [".collection-card__new", ".collection-proficiency__stamp"],
  "daily/daily.css": [".daily-board-notice", ".daily-clock"],
  "practice/practice.css": [
    ".practice-hud__mode",
    ".practice-hud__outcome",
    ".practice-hud__seat",
    ".practice-result__meta",
    ".practice-thinking",
    ".practice-tier__stat-value",
  ],
  "puzzles/puzzles.css": [".goal-placard__eyebrow", ".goal-placard__label", ".goal-placard__rule"],
  "settings/settings.css": [".settings-slider-scale"],
  "together/together.css": [".chat-message__meta"],
  "tutorial/tutorial.css": [
    ".coach__count",
    ".coach__eyebrow",
    ".field-guide-button",
    ".tutorial-hud__badge",
    ".tutorial-hud__exit",
    ".tutorial-hud__step",
    ".tutorial-result__next-title",
  ],
};

const readSheet = (sheet: string): string => readFrom(`src/${sheet}`);

const scale = new Map([...readSheet("typescale.css").matchAll(/--type-([a-z0-9]+):\s*(\d+)px;/g)].map((found) => [found[1] ?? "", Number(found[2])]));

function pixels(value: string): number | undefined {
  const step = /^var\(--type-([a-z0-9]+)\)$/.exec(value)?.[1];
  if (step !== undefined) return scale.get(step);
  const px = /^([\d.]+)px$/.exec(value)?.[1];
  return px === undefined ? undefined : Number(px);
}

/** The last class a selector names, its `:not()`s aside: the one its rule draws. */
function lastClass(selector: string): string {
  return [...selector.replace(/:not\([^)]*\)/g, "").matchAll(/\.[a-z][\w-]*/g)].at(-1)?.[0] ?? selector;
}

/** The last class each of `sheet`'s rules under `min` px sets the size of. */
function under(sheet: string, min: number): string[] {
  const found = parseSheet(readSheet(sheet)).rules.flatMap(({ selectors, decls }) => {
    const size = pixels(decls.get("font-size") ?? "");
    return size === undefined || size >= min ? [] : selectors.map(lastClass);
  });
  return [...new Set(found)].sort();
}

describe("R9987001 a menu's plaque", () => {
  it("R9987001 is one button named by its words, with its emblem before them and its tag at the end", () => {
    render(
      <Plaque name="Puzzles" icon={<svg data-testid="emblem" aria-hidden="true" />} end={<ResetTag period="day" />} className="mine">
        <span className="plaque__line">Find the winning turn</span>
      </Plaque>,
    );
    const plaque = screen.getByRole("button", { name: /^Puzzles ?Find the winning turn ?Resets in / });
    expect(plaque).toHaveClass("button-plaque", "mine");
    expect(plaque).toHaveAttribute("type", "button");
    expect(plaque.firstElementChild).toBe(screen.getByTestId("emblem"));
    expect(plaque.lastElementChild).toBe(screen.getByTestId(RESET_TAG_TESTID));
  });

  it("R9987001 its name is larger than its line, and its line is a description's size", () => {
    const rules = parseSheet(readSheet("plaque/plaque.css")).rules;
    const size = (selector: string): number => pixels(rules.find((rule) => rule.selectors.includes(selector))?.decls.get("font-size") ?? "") ?? 0;
    expect(size(".plaque__line")).toBeGreaterThanOrEqual(LINE_MIN_PX);
    expect(size(".plaque__name")).toBeGreaterThan(size(".plaque__line"));
    expect(size(".plaque__tag")).toBeGreaterThanOrEqual(WORD_MIN_PX);
  });

  it("R9987001 no menu sets a word under 14 px, but for the listed ones", () => {
    const small = Object.fromEntries(MENU_SHEETS.map((sheet) => [sheet, under(sheet, WORD_MIN_PX)]).filter(([, found]) => found?.length !== 0));
    expect(small).toEqual(SMALLER);
  });
});
