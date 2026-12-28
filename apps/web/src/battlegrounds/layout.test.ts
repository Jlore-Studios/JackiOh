// #9527: Battlegrounds on a phone held on its side, and clear of its notch and home bar. The sheet is read as text,
// comments cut out; spec 66 (e2e/cypress/e2e/66-battlegrounds.cy.ts) measures the drawn layout.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { upTo } from "../breakpoints.ts";

const HERE = dirname(fileURLToPath(import.meta.url));
const sheet = readFileSync(join(HERE, "battlegrounds.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, " ");

const SIDEWAYS = `@media (orientation: landscape) and ${upTo("short")} {`;

describe("#9527 Battlegrounds on a phone", () => {
  it("#9527 every Battlegrounds screen keeps inside the safe-area insets", () => {
    const start = sheet.indexOf(".bg-screen {");
    expect(start, "the screen's rule").toBeGreaterThanOrEqual(0);
    // Outside every `@media`, so it holds at every size.
    expect(start).toBeLessThan(sheet.indexOf("@media"));
    const body = sheet.slice(start, sheet.indexOf("}", start)).replace(/\s+/g, " ");
    const padding = ["top", "right", "bottom", "left"].map((side) => `env(safe-area-inset-${side}, 0px)`).join(" ");
    expect(body).toContain(`padding: ${padding};`);
  });

  it("#9262 the streak leaves the tile's line on a phone, where eight tiles have no room for it", () => {
    const phone = sheet.indexOf(`@media ${upTo("phone")} {`);
    expect(phone, "the phone's block").toBeGreaterThanOrEqual(0);
    const start = sheet.indexOf(".bg-standing__streak {", phone);
    expect(start).toBeGreaterThanOrEqual(0);
    expect(sheet.slice(start, sheet.indexOf("}", start))).toContain("position: absolute;");
  });

  it("#9255 a survivor's art fills its circle, and a warband of six takes a second line", () => {
    const rule = (selector: string): string => {
      const start = sheet.indexOf(`${selector} {`);
      expect(start, selector).toBeGreaterThanOrEqual(0);
      return sheet.slice(start, sheet.indexOf("}", start));
    };
    expect(rule(".bg-portrait > :is(.portrait-art, .cf-art)")).toContain("height: 100%;");
    expect(rule(".bg-sum .bg-portrait")).toContain("overflow: hidden;");
    expect(rule(".bg-placed__row")).toContain("flex-wrap: wrap;");
  });

  it("#9527 the sideways phone's block comes last", () => {
    const at = sheet.indexOf(SIDEWAYS);
    expect(at, SIDEWAYS).toBeGreaterThanOrEqual(0);
    // The blocks before it set some of the same selectors at equal specificity.
    expect(sheet.lastIndexOf("@media")).toBe(at);
  });
});
