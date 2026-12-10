// The storefront's category nav (#5818, part of #5816): the four tabs as a `tablist`, with the
// arrow-key movement `Tabs` owns (Left/Right/Home/End; the vertical desktop rail keeps that, with no
// Up/Down). The tab is the URL's (`?c=`, `shopCategoryOf`), so Back and a shared link return to it;
// a change replaces the address. The panels wrapper keeps the scrolling body's test id, so the page
// still never scrolls and only the category body does (R1579000). Every category stays mounted, the
// inactive ones `hidden`: a spend's answer folds into the panels that show it, the token picker's
// bars among them, with no read on a category's next visit (R3211000).

import type { ReactElement, ReactNode } from "react";

import { t } from "../i18n/i18n.ts";
import { navigate } from "../net/navigate.ts";
import { Tabs } from "../tabs/Tabs.tsx";
import { shopTestid } from "./shop.ts";
import { SHOP_CATEGORIES, shopPath, type ShopCategory } from "./storefront.ts";

export const storefrontNavTestid = {
  nav: "storefront-nav",
  tab: (category: ShopCategory): string => `storefront-tab-${category}`,
  panel: (category: ShopCategory): string => `storefront-panel-${category}`,
} as const;

/** Each text is its own literal, so the translation guard sees it, as the Collection's labels do. */
function labelOf(category: ShopCategory): string {
  switch (category) {
    case "featured":
      return t("Featured");
    case "packs":
      return t("Card packs");
    case "cosmetics":
      return t("Cosmetics");
    case "tokens":
      return t("Tokens");
  }
}

export default function StorefrontNav({
  category,
  panels,
}: {
  category: ShopCategory;
  panels: Record<ShopCategory, ReactNode>;
}): ReactElement {
  return (
    <Tabs<ShopCategory>
      label={t("Shop categories")}
      idPrefix="shop"
      testId={storefrontNavTestid.nav}
      panelsClassName="storefront-panels"
      panelsTestId={shopTestid.body}
      keepMounted
      value={category}
      onChange={(next) => {
        navigate(shopPath(next), { replace: true });
      }}
      items={SHOP_CATEGORIES.map((id) => ({
        id,
        label: labelOf(id),
        testId: storefrontNavTestid.tab(id),
        panelTestId: storefrontNavTestid.panel(id),
        panel: panels[id],
      }))}
    />
  );
}
