// The Shop's section medallions (R10187000): our own line drawings, one per category. Keyed by the category's type, so a
// new category does not compile without one.

import type { ReactElement } from "react";

import type { ShopCategory } from "./storefront.ts";

const DRAWINGS: Readonly<Record<ShopCategory, ReactElement>> = {
  /** A star over a stand. */
  featured: (
    <>
      <path d="M12 3 L14.1 7.6 L19 8.2 L15.4 11.6 L16.3 16.4 L12 14 L7.7 16.4 L8.6 11.6 L5 8.2 L9.9 7.6 Z" />
      <path d="M6.5 20.5 H17.5" />
    </>
  ),
  /** A sealed pack, its two crimps and its emblem. */
  packs: (
    <>
      <path d="M6.5 3 H17.5 V21 H6.5 Z" />
      <path d="M6.5 6.4 H17.5 M6.5 17.6 H17.5" />
      <path d="M12 9.2 L14.4 12 L12 14.8 L9.6 12 Z" />
    </>
  ),
  /** A framed picture on its nail. */
  cosmetics: (
    <>
      <path d="M4 8 H20 V20.5 H4 Z" />
      <path d="M8.5 8 L12 3.5 L15.5 8" />
      <path d="M6.5 18 L10.5 13 L13 16 L15 14 L17.5 18" />
      <circle cx="15.4" cy="11.2" r="1.1" />
    </>
  ),
  /** Two stacked tokens, the front one cut with a diamond. */
  tokens: (
    <>
      <circle cx="10" cy="13.5" r="6.8" />
      <path d="M10 10.2 L13 13.5 L10 16.8 L7 13.5 Z" />
      <path d="M10.6 4.2 A6.8 6.8 0 0 1 19.4 13" />
    </>
  ),
};

export function Medallion({ category }: { category: ShopCategory }): ReactElement {
  return (
    <span className="shop-medallion__disc" aria-hidden="true">
      <svg
        viewBox="0 0 24 24"
        width="28"
        height="28"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.6"
        strokeLinejoin="round"
        strokeLinecap="round"
        focusable="false"
      >
        {DRAWINGS[category]}
      </svg>
    </span>
  );
}
