// The Shop storefront's frame (#5818, part of #5816): `?c=` names the category (as `?section=` does the
// Collection's, R3734000), so Back and a shared link return to it.

import { paths } from "../net/navigate.ts";

/** In tab order. */
export const SHOP_CATEGORIES = ["featured", "packs", "cosmetics", "tokens"] as const;
export type ShopCategory = (typeof SHOP_CATEGORIES)[number];

/** The tab `?c=` names; a missing or unknown name opens Featured. */
export function shopCategoryOf(search: string): ShopCategory {
  const named = new URLSearchParams(search).get("c");
  return SHOP_CATEGORIES.find((category) => category === named) ?? "featured";
}

/** Always with its query, as the Collection's sections do. */
export function shopPath(category: ShopCategory): string {
  return `${paths.shop}?c=${category}`;
}
