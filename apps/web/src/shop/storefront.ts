// The Shop storefront's frame (#5818, part of #5816): the categories the tablist offers, which `?c=`
// names (as `?section=` names the Collection's, `collection/collection.ts`, R3734000), and the path a
// category lives at, so Back and a shared link return to it (`net/navigate.ts`).

import { paths } from "../net/navigate.ts";

/** The storefront's categories, in tab order: the hero first, then today's panels. */
export const SHOP_CATEGORIES = ["featured", "packs", "cosmetics", "tokens"] as const;
export type ShopCategory = (typeof SHOP_CATEGORIES)[number];

/** The tab `?c=` names; a missing or unknown name opens Featured. */
export function shopCategoryOf(search: string): ShopCategory {
  const named = new URLSearchParams(search).get("c");
  return SHOP_CATEGORIES.find((category) => category === named) ?? "featured";
}

/** A category's address, always with its query, as the Collection's sections do. */
export function shopPath(category: ShopCategory): string {
  return `${paths.shop}?c=${category}`;
}
