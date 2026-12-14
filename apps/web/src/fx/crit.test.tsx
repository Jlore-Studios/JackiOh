// R5865550: a critical strike's damage number shows a "!" after it (`damage.crit`, R5865000). The effects layer's
// splat prints it and pops harder in a molten colour (fx/dom.ts, fx.css); the classic `.damage-pop` prints it too
// (game/Card.tsx's PopLayer, read off the burst's events by game/Board.tsx's `popsFrom`), so a reader with the
// layer off sees it; under reduced motion neither moves. The planner's half is in cues.test.ts.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import type { GameEvent } from "@jackioh/shared";
import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { popsFrom } from "../game/Board.tsx";
import { PopLayer } from "../game/Card.tsx";
import { fullBoardView } from "../test/fixtures.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { CRIT_MARK, mountDomEffect } from "./dom.ts";
import type { FxBox, FxDomCue } from "./types.ts";

const here = dirname(fileURLToPath(import.meta.url));
const fxCss = readFileSync(join(here, "fx.css"), "utf8");
const animationsCss = readFileSync(join(here, "..", "game", "animations.css"), "utf8");
const boardCss = readFileSync(join(here, "..", "game", "board.css"), "utf8");

const AT: FxBox = { x: 100, y: 200, width: 80, height: 120 };
const anchor = { kind: "testid", testid: "card-u1" } as const;
const SPLAT: FxDomCue = { kind: "splat", tone: "damage", amount: 6, at: anchor, delayMs: 0, durationMs: 950 };

/** The body of the first rule whose selector list is exactly `selector`. */
function ruleBody(css: string, selector: string): string {
  const at = css.indexOf(`${selector} {`);
  if (at < 0) throw new Error(`no rule ${selector}`);
  return css.slice(at, css.indexOf("}", at));
}

afterEach(() => {
  cleanup();
  document.body.innerHTML = "";
});

describe("R5865550 a critical strike's number shows a \"!\"", () => {
  it("R5865550 a crit splat writes its amount then the \"!\" and is marked crit; a plain one is not", () => {
    const root = document.body.appendChild(document.createElement("div"));
    const crit = mountDomEffect(root, { ...SPLAT, crit: true }, { at: AT });
    expect(crit?.el.getAttribute("data-amount")).toBe(`-6${CRIT_MARK}`);
    expect(crit?.el.getAttribute("data-crit")).toBe("true");
    expect(crit?.el.textContent).toBe("");
    const plain = mountDomEffect(root, SPLAT, { at: AT });
    expect(plain?.el.getAttribute("data-amount")).toBe("-6");
    expect(plain?.el.hasAttribute("data-crit")).toBe(false);
    expect(CRIT_MARK).toBe("!");
  });

  it("R5865550 the \"!\" follows the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      const root = document.body.appendChild(document.createElement("div"));
      expect(mountDomEffect(root, { ...SPLAT, crit: true }, { at: AT })?.el.getAttribute("data-amount")).toBe(`-${arabicDigits(6)}!`);
      expect(render(<PopLayer pops={{ damage: 6, crit: true }} />).container.querySelector(".damage-pop")?.textContent).toBe(`${arabicDigits(6)}!`);
    } finally {
      restore();
    }
  });

  it("R5865550 the classic damage pop prints the \"!\" and is marked crit, from the burst's crit event alone", () => {
    const layer = render(<PopLayer pops={{ damage: 6, crit: true }} />).container;
    const pop = layer.querySelector(".damage-pop");
    expect(pop?.textContent).toBe("6!");
    expect(pop?.getAttribute("data-crit")).toBe("true");
    cleanup();
    const plain = render(<PopLayer pops={{ damage: 6, heal: 2 }} />).container;
    expect(plain.querySelector(".damage-pop")?.textContent).toBe("6");
    expect(plain.querySelector(".damage-pop")?.hasAttribute("data-crit")).toBe(false);

    const view = fullBoardView();
    const unit = view.opponent.units.find((u) => u !== null);
    if (unit === undefined || unit === null) throw new Error("the fixture has an enemy unit");
    const testId = `card-${unit.instanceId}`;
    const hit = (crit: boolean): GameEvent => ({ type: "damage", sourceId: null, targetId: unit.instanceId, amount: 5, combat: true, ...(crit ? { crit: true } : {}) });
    const frames = new Map([[testId, "damage" as const]]);
    expect(popsFrom(view, undefined, [{ frames, events: [hit(true)] }]).get(testId)).toEqual({ damage: 5, crit: true });
    expect(popsFrom(view, undefined, [{ frames, events: [hit(false)] }]).get(testId)).toEqual({ damage: 5 });
  });

  it("R5865550 the crit splat is larger, molten and punches harder; the classic pop is gold and larger, its punch off under Reduce motion", () => {
    const splat = ruleBody(fxCss, '.fx-splat[data-crit="true"]');
    expect(splat).toContain("--fx-splat-color: var(--fx-crit)");
    expect(splat).toContain("animation-name: fx-splat-crit");
    expect(fxCss).toContain("@keyframes fx-splat-crit");
    expect(fxCss).toMatch(/--fx-crit: color-mix\(in srgb, var\(--pal-ember-500\)/);
    // Under reduced motion every splat is hidden (R200) and the classic pop's duration collapses (BUILD M5-T4).
    expect(fxCss).toMatch(/@media \(prefers-reduced-motion: reduce\) \{[\s\S]*?\.fx-dom > \* \{\s*visibility: hidden;/);
    expect(ruleBody(animationsCss, '.damage-pop[data-crit="true"]')).toContain("color: var(--pal-gold-300)");
    expect(ruleBody(animationsCss, '.game:not([data-reduced-motion="true"]) .damage-pop[data-crit="true"]')).toContain("animation-name: jk-crit-pop");
    expect(animationsCss).toContain("@keyframes jk-crit-pop");
    expect(ruleBody(boardCss, '.damage-pop[data-crit="true"]')).toContain("--crit-number-scale: 1.3");
  });
});
