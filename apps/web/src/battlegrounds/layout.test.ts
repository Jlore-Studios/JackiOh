// #9527: Battlegrounds on a phone held on its side, and clear of its notch and home bar. The sheets are read as text,
// comments cut out; spec 66 (e2e/cypress/e2e/66-battlegrounds.cy.ts) measures the drawn layout.

import { globSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { upTo } from "../breakpoints.ts";

const HERE = dirname(fileURLToPath(import.meta.url));
const read = (name: string): string => readFileSync(join(HERE, name), "utf8").replace(/\/\*[\s\S]*?\*\//g, " ");
const sheet = read("battlegrounds.css");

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

  it("#9950 on a phone a tile of the standings shows its Health alone, where eight tiles have no room for the Armor too", () => {
    const standings = read("standings.css");
    const start = standings.indexOf(".bg-standing__plus {");
    expect(start).toBeGreaterThanOrEqual(0);
    expect(start).toBeLessThan(standings.indexOf("@media"));
    expect(standings.slice(start, standings.indexOf("}", start))).toContain("display: none;");
    // #9262: the streak is said in the tile's note, and never drawn on the tile.
    expect(standings).not.toContain("streak");
  });

  it("#9255 a survivor's art fills its circle, and a warband of six takes a second line", () => {
    const rule = (name: string, selector: string): string => {
      const text = read(name);
      const start = text.indexOf(`${selector} {`);
      expect(start, selector).toBeGreaterThanOrEqual(0);
      return text.slice(start, text.indexOf("}", start));
    };
    expect(rule("battlegrounds.css", ".bg-portrait > :is(.portrait-art, .cf-art)")).toContain("height: 100%;");
    expect(rule("between.css", ".bg-sum .bg-portrait")).toContain("overflow: hidden;");
    expect(rule("places.css", ".bg-placed__row")).toContain("flex-wrap: wrap;");
  });

  it("#9527 the sideways phone's block comes last in every sheet that has one", () => {
    const sideways = globSync(["*.css", "shop/*.css", "fight/*.css"], { cwd: HERE }).filter((name) => read(name).includes(SIDEWAYS));
    // The screens a phone on its side lays out anew.
    expect(sideways).toEqual(expect.arrayContaining(["between.css", "fight/fight.css", "picks.css", "shop/heroSeat.css", "shop/shop.css", "standings.css"]));
    // The blocks before it set some of the same selectors at equal specificity.
    for (const name of sideways) expect(read(name).lastIndexOf("@media"), name).toBe(read(name).indexOf(SIDEWAYS));
  });
});
