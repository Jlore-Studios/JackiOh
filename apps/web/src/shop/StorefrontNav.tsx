// The storefront's category nav (#5818, part of #5816): `Tabs` owns the arrow keys (no Up/Down on the vertical
// rail). The tab is the URL's (`?c=`), so Back and a shared link return to it. The panels wrapper keeps the
// scrolling body's test id: only the category body scrolls (R1579000). Inactive categories stay mounted,
// `hidden`, so a spend's answer folds into them with no read on the next visit (R3211000). R10187000: each tab is a
// medallion over its word, and a changed section starts at its top, since the panels share the one scroller.

import { useLayoutEffect, useRef, type ReactElement, type ReactNode } from "react";

import { t } from "../i18n/i18n.ts";
import { navigate } from "../net/navigate.ts";
import { Tabs } from "../tabs/Tabs.tsx";
import { Medallion } from "./medallions.tsx";
import { shopTestid } from "./shop.ts";
import { SHOP_CATEGORIES, shopPath, type ShopCategory } from "./storefront.ts";

export const storefrontNavTestid = {
  nav: "storefront-nav",
  tab: (category: ShopCategory): string => `storefront-tab-${category}`,
  panel: (category: ShopCategory): string => `storefront-panel-${category}`,
} as const;

/** Each text is its own literal, so the translation guard sees it. */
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
  const panelsBody = useRef<HTMLDivElement | null>(null);
  useLayoutEffect(() => {
    if (panelsBody.current !== null) panelsBody.current.scrollTop = 0;
  }, [category]);
  return (
    <Tabs<ShopCategory>
      label={t("Shop categories")}
      idPrefix="shop"
      testId={storefrontNavTestid.nav}
      panelsClassName="storefront-panels"
      panelsTestId={shopTestid.body}
      panelsRef={panelsBody}
      keepMounted
      value={category}
      onChange={(next) => {
        navigate(shopPath(next), { replace: true });
      }}
      items={SHOP_CATEGORIES.map((id) => ({
        id,
        label: (
          <span className="shop-medallion">
            <Medallion category={id} />
            <span className="shop-medallion__word">{labelOf(id)}</span>
          </span>
        ),
        testId: storefrontNavTestid.tab(id),
        panelTestId: storefrontNavTestid.panel(id),
        panel: panels[id],
      }))}
    />
  );
}
