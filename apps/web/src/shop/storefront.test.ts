// The storefront's categories (#5818, part of #5816): `?c=` names the tab, an unknown name falls
// back to Featured, and every tab has the address Back and a shared link return to.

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
