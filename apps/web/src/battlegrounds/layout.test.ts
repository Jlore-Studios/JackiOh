// #9527: Battlegrounds on a phone held on its side, and clear of its notch and home bar. The sheets are read as text,
// comments cut out; spec 66 (e2e/cypress/e2e/66-battlegrounds.cy.ts) measures the drawn layout.

import { globSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { upTo } from "../breakpoints.ts";
import { parseSheet, type Rule } from "../test/cssSheet.ts";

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

  it("#10318 a tile of the standings shows its Armor once: beside the Health, or on the portrait on a phone, whose bar has no room for it", () => {
    const standings = read("standings.css");
    const shown = (selector: string): (string | undefined)[][] =>
      rulesOf("standings.css")
        .filter((rule) => rule.selectors.includes(selector) && rule.decls.has("display"))
        .map((rule) => [rule.media ?? "", rule.decls.get("display")]);
    const wide = "@media (min-width: 601px)";
    const sideways = SIDEWAYS.slice(0, -2);
    expect(shown(".bg-standing__plus")).toEqual([["", "none"], [wide, "inline"], [sideways, "none"]]);
    expect(shown(".bg-standing__shield")).toEqual([[wide, "none"], [sideways, "block"]]);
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

  it("#10880 the sum's star is a box its own number is centered in", () => {
    const rules = rulesOf("between.css").filter((rule) => rule.selectors.some((selector) => selector.endsWith(".bg-sum__tier")));
    const box = rules.find((rule) => rule.media === null)?.decls;
    // The star's svg is laid over this box, whatever its size.
    expect(box?.get("position")).toBe("relative");
    expect(box?.get("width")).toBeDefined();
    // tierStar.css centers the number with its `display: grid`, which this later sheet would override.
    expect(rules.filter((rule) => rule.decls.has("display"))).toEqual([]);
  });

  it("#9527 the sideways phone's block comes last in every sheet that has one", () => {
    const sideways = globSync(["*.css", "shop/*.css", "fight/*.css"], { cwd: HERE }).filter((name) => read(name).includes(SIDEWAYS));
    // The screens a phone on its side lays out anew.
    expect(sideways).toEqual(expect.arrayContaining(["between.css", "fight/fight.css", "picks.css", "shop/heroSeat.css", "shop/shop.css", "standings.css"]));
    // The blocks before it set some of the same selectors at equal specificity.
    for (const name of sideways) expect(read(name).lastIndexOf("@media"), name).toBe(read(name).indexOf(SIDEWAYS));
  });
});

describe("R10318001 what a card says on a small screen", () => {
  it("R10318001 a Unit's name wraps whole in the tavern and in a fight, and the card game's still ends its one line", () => {
    const [rule, ...more] = rulesOf("names.css");
    expect(more).toEqual([]);
    expect(rule?.media ?? null).toBeNull();
    expect(rule?.decls.get("white-space")).toBe("normal");
    expect(rule?.decls.get("height")).toBe("auto");
    // Nothing outside the mode's own two roots.
    for (const selector of rule?.selectors ?? []) expect(selector).toMatch(/^:is\(\.bg-card, \.bg-battle\) /);
    expect(read("../cards/cards.css")).toMatch(/\.cf \.card-name \{[^}]*white-space: nowrap;/);
  });

  it("R10318001 a pick's words stand beside its cards on a phone, either way up", () => {
    const shown = rulesOf("picks.css")
      .filter((rule) => rule.selectors.includes(".bg-find__words") && rule.decls.has("display"))
      .map((rule) => [rule.media ?? "", rule.decls.get("display")]);
    expect(shown).toEqual([["", "none"], ["@media (max-width: 600px) and (orientation: portrait)", "grid"], [SIDEWAYS.slice(0, -2), "grid"]]);
  });
});

/** The last class a selector names: the element a rule dresses, whatever it stands in. */
const lastClass = (selector: string): string | undefined => selector.match(/\.[\w-]+/g)?.at(-1);

const rulesOf = (name: string): Rule[] => parseSheet(readFileSync(join(HERE, name), "utf8")).rules;

describe("#10156 Battlegrounds' round controls in WebKit", () => {
  const sheets = globSync("**/*.css", { cwd: HERE }).flatMap((name) => rulesOf(name).map((rule) => ({ name, rule })));

  /** The rules of `name` whose selector is exactly `selector`, under any `@media` or none. */
  const only = (name: string, selector: string): Rule[] => rulesOf(name).filter((rule) => rule.selectors.includes(selector));

  // WebKit sizes such an element's width from what it holds on a later layout; Chromium does not show it.
  it("#10156 no Battlegrounds control takes its width from a percentage height", () => {
    const round = new Set(
      sheets
        .filter(({ rule }) => (rule.decls.get("aspect-ratio") ?? "auto") !== "auto")
        .flatMap(({ rule }) => rule.selectors.map(lastClass)),
    );
    expect([...round]).toEqual(expect.arrayContaining([".bg-bartender__face"]));
    const unsized = sheets
      .filter(({ rule }) => rule.decls.get("height")?.includes("%") === true)
      .filter(({ rule }) => /^$|auto|content/.test(rule.decls.get("width") ?? ""))
      .flatMap(({ name, rule }) => rule.selectors.filter((selector) => round.has(lastClass(selector))).map((selector) => `${name}: ${selector}`));
    expect(unsized).toEqual([]);
  });

  it("#10156 the counter's buttons and the bartender are as wide as their row is high", () => {
    for (const [name, selector] of [
      ["shop/shop.css", ".bg-control"],
      ["bartender/bartender.css", ".bg-keeper .bg-bartender .bg-bartender__face"],
    ] as const) {
      const [rule, ...more] = only(name, selector);
      expect(more, selector).toEqual([]);
      expect(rule?.decls.get("width"), selector).toContain("var(--counter)");
      expect(rule?.decls.get("height"), selector).toBe(rule?.decls.get("width"));
    }
    const rows = rulesOf("shop/shop.css").filter((rule) => rule.decls.has("grid-template-rows") && rule.selectors.some((selector) => lastClass(selector) === ".bg-shop"));
    expect(rows.filter((rule) => rule.media !== null)).toHaveLength(2);
    for (const rule of rows) {
      expect(rule.decls.get("grid-template-rows"), rule.media ?? "upright").toContain("var(--counter)");
      // Sideways the row has a height of its own, so the variable is set to it there.
      expect(rule.decls.has("--counter") || rule.media === null, rule.media ?? "upright").toBe(true);
    }
  });

  it("#10156 the hero's seat is a size container upright only", () => {
    const types = only("shop/heroSeat.css", ".bg-seat")
      .filter((rule) => rule.decls.has("container-type"))
      .map((rule) => [rule.media, rule.decls.get("container-type")]);
    expect(types).toEqual([
      [null, "size"],
      ["@media (orientation: landscape)", "normal"],
    ]);
  });
});

describe("#10877 the shop bar on an upright phone", () => {
  const PORTRAIT = "@media (max-width: 600px) and (orientation: portrait)";
  const LANDSCAPE = "@media (orientation: landscape)";
  const SHORT = SIDEWAYS.slice(0, -2);
  const shopRules = (): Rule[] => rulesOf("shop/shop.css");
  const decls = (selector: string, media: string | null, prop: string) =>
    shopRules().find((rule) => rule.selectors.includes(selector) && rule.media === media && rule.decls.has(prop))?.decls;

  it("#10877 an upright phone stacks the bar: the hint keeps its row, the buttons sit below it", () => {
    const bar = decls(".bg-bar", PORTRAIT, "display");
    expect(bar?.get("display")).toBe("grid");
    expect(bar?.get("grid-template-columns")).toBe("minmax(0, 1fr) minmax(0, 1fr)");
    const hint = decls(".bg-hint", PORTRAIT, "grid-column");
    expect(hint?.get("grid-column")).toBe("1 / -1");
    expect(hint?.get("-webkit-line-clamp")).toBe("4");
    // The base row stands the buttons before the words; here the hint comes first.
    expect(decls(".bg-bar button", PORTRAIT, "order")?.get("order")).toBe("0");
    // An odd one out takes the whole row.
    expect(
      shopRules().some(
        (rule) =>
          rule.media === PORTRAIT &&
          rule.selectors.includes(".bg-bar > button:last-child:nth-of-type(odd)") &&
          rule.decls.get("grid-column") === "1 / -1",
      ),
    ).toBe(true);
  });

  it("#10877 the portrait block sits before the sideways block, and landscape and desktop are untouched", () => {
    const text = read("shop/shop.css");
    expect(text.indexOf(PORTRAIT)).toBeGreaterThanOrEqual(0);
    expect(text.indexOf(PORTRAIT)).toBeLessThan(text.indexOf(SIDEWAYS));
    // The upright base row and the two landscape treatments keep their declarations.
    expect(decls(".bg-bar", null, "display")?.get("display")).toBe("flex");
    expect(decls(".bg-hint", null, "-webkit-line-clamp")?.get("-webkit-line-clamp")).toBe("3");
    expect(decls(".bg-bar", LANDSCAPE, "flex-direction")?.get("flex-direction")).toBe("column");
    expect(decls(".bg-bar button", LANDSCAPE, "order")?.get("order")).toBe("0");
    expect(decls(".bg-hint", LANDSCAPE, "-webkit-line-clamp")?.get("-webkit-line-clamp")).toBe("6");
    expect(decls(".bg-bar", SHORT, "display")?.get("display")).toBe("grid");
    expect(decls(".bg-bar", SHORT, "grid-template-columns")?.get("grid-template-columns")).toBe("minmax(0, 1fr) minmax(0, 1fr)");
    expect(decls(".bg-hint", SHORT, "-webkit-line-clamp")?.get("-webkit-line-clamp")).toBe("4");
  });

  it("#10877 the stacked buttons keep the shared minimum tap size", () => {
    expect(decls(".bg-bar", null, "min-height")?.get("min-height")).toBe("var(--hit-min)");
    for (const rule of shopRules().filter((rule) => rule.media === PORTRAIT)) {
      for (const prop of ["height", "min-height"] as const) {
        const value = rule.decls.get(prop);
        if (value === undefined) continue;
        const px = Number(value.replace("px", ""));
        expect(Number.isNaN(px) || px >= 44, `${rule.selectors.join(", ")} ${prop}: ${value}`).toBe(true);
      }
    }
  });
});

describe("#10298 what is left of the hero power, in the fight's strip", () => {
  const strip = ".bg-battle .bg-fight-augments > .bg-powericon";
  const decls = (name: string, selector: string, media: string | null) =>
    rulesOf(name).find((rule) => rule.selectors.includes(selector) && rule.media === media)?.decls;

  it("#10298 hangs centered under the icon, as the shop's does", () => {
    // The words set no inline inset of their own, so the icon's grid is what centers them.
    expect([...(decls("shop/heroSeat.css", ".bg-power__left", null)?.keys() ?? [])].filter((key) => /^(left|right|inset|inset-inline.*)$/.test(key))).toEqual([]);
    for (const [name, selector] of [
      ["shop/heroSeat.css", ".bg-power"],
      ["fight/fight.css", strip],
    ] as const) {
      const icon = decls(name, selector, null);
      expect(icon?.get("position"), selector).toBe("relative");
      expect(icon?.get("display"), selector).toBe("grid");
      expect(icon?.get("place-items"), selector).toBe("center");
    }
  });

  it("#10298 ends at the icon's edge where the strip's last column meets a sideways phone's", () => {
    const sideways = SIDEWAYS.replace(/ \{$/, "");
    expect(decls("fight/fight.css", ".bg-battle .bg-fight-augments", sideways)?.get("inset-inline")).toBe("auto 0");
    expect(decls("fight/fight.css", `${strip}:nth-last-child(-n + 2) > .bg-power__left`, sideways)?.get("inset-inline-end")).toBe("0");
  });
});
