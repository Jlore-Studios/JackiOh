// The storefront's categories (#5818, part of #5816).

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { paths } from "../net/navigate.ts";
import { SHOP_CATEGORIES, shopCategoryOf, shopPath, type ShopCategory } from "./storefront.ts";

describe("the storefront's categories", () => {
  it("names four tabs, the hero first", () => {
    expect(SHOP_CATEGORIES).toEqual(["featured", "packs", "cosmetics", "tokens"]);
  });

  it("?c= names the tab", () => {
    const named: [string, ShopCategory][] = [
      ["featured", "featured"],
      ["packs", "packs"],
      ["cosmetics", "cosmetics"],
      ["tokens", "tokens"],
    ];
    for (const [query, category] of named) expect(shopCategoryOf(`?c=${query}`), query).toBe(category);
  });

  it("a missing or unknown ?c= opens Featured", () => {
    expect(shopCategoryOf("")).toBe("featured");
    expect(shopCategoryOf("?c=bogus")).toBe("featured");
    expect(shopCategoryOf("?c=")).toBe("featured");
  });

  it("every tab has its address on /shop", () => {
    for (const category of SHOP_CATEGORIES) expect(shopPath(category)).toBe(`${paths.shop}?c=${category}`);
  });
});

describe("R10187000 the cabinet's sheet", () => {
  const sheet = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "storefront.css"), "utf8")
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/\s+/g, " ");

  it("R10187000 the dissolve moves opacity alone, with no forwards fill, and is off under reduced motion and Low graphics", () => {
    const frames = sheet.split("@keyframes ").slice(1);
    expect(frames.map((frame) => frame.slice(0, frame.indexOf(" ")))).toEqual(["shop-section-arrive"]);
    const stops = frames[0]!.slice(0, frames[0]!.indexOf("} }"));
    expect(stops.split(";").slice(0, -1).map((stop) => stop.slice(stop.lastIndexOf("{") + 1).trim())).toEqual(["opacity: 0", "opacity: 1"]);

    // The one rule that animates, behind the system's switch and both of ours; nothing in the sheet transitions.
    expect(sheet.match(/(?<![\w-])(?:animation|transition)[\w-]*:/g)).toEqual(["animation:"]);
    expect(sheet).toContain(
      '@media (prefers-reduced-motion: no-preference) { :root:not([data-reduce-motion="true"], [data-low-graphics="true"]) ' +
        '.storefront-panels > [role="tabpanel"]:not([hidden]) { animation: shop-section-arrive var(--motion-fast) var(--ease-out); } }',
    );
  });

  it("R10187000 nothing that holds the panels becomes the box their fixed dialogs are placed in", () => {
    for (const rule of sheet.split("}")) {
      const body = rule.slice(rule.lastIndexOf("{") + 1);
      expect(body, rule).not.toMatch(/(?<![\w-])(?:transform|filter|backdrop-filter|perspective|isolation|contain|will-change):/);
    }
  });
});
