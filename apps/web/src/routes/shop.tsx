// `/shop`: the card pack storefront (#5816, #5818, SPEC §14.1, §14.3–§14.6, R1580000). The frame is
// one cabinet of wood and brass that stands still while its section changes (R10187000): a top bar
// with the way back, the Shop's name, the
// wallet and the held-packs badge; a four-category tablist driven by `?c=` (`shop/storefront.ts`);
// the Featured hero for the newest set that ships, over the featured cosmetics and the hero bundles (R10042001); the Card Packs grid with its product detail and
// the held-packs tray into the opening scene; and the Cosmetics and Tokens sections. Each panel holds
// its own reads, and each spend's answer folds into the panels that show it, all of which stay
// mounted: a buy's, the hero's or the grid's, into both of their wallets and the held packs, an
// opening's into the shelf's count, the pity and the token bars (R3211000). What no answer carries is read once, when the opening scene closes, not once per
// spend. The client decides nothing (CLAUDE.md rule 7): a refused read says why in its panel.
// Gated like `/collection` (main.tsx). The page never scrolls: the category body scrolls inside the
// frame (R1579000); the opening scene plays full screen, over everything.

import { useEffect, useRef, useState, type ReactElement } from "react";

import { forgetOwnedCosmetics } from "../cards/ownedFullArt.ts";
import type { BoughtPackResponse, WalletResponse, OpenedCosmeticPackResponse, OpenedPackResponse, OpeningBarsAnswer } from "../net/api.ts";
import { t } from "../i18n/i18n.ts";
import { paths, useSearch } from "../net/navigate.ts";
import PackOpening from "../packs/PackOpening.tsx";
import CosmeticOffers from "../shop/CosmeticOffers.tsx";
import CosmeticPacks from "../shop/CosmeticPacks.tsx";
import FeaturedHero from "../shop/FeaturedHero.tsx";
import Shop from "../shop/Shop.tsx";
import { shopTestid } from "../shop/shop.ts";
import StorefrontNav from "../shop/StorefrontNav.tsx";
import StorefrontTopBar from "../shop/StorefrontTopBar.tsx";
import { shopCategoryOf, type ShopCategory } from "../shop/storefront.ts";
import TokenPicker from "../shop/TokenPicker.tsx";
import { followInApp } from "./nav.tsx";

import "../shop/storefront.css";

export const shopRouteTestid = {
  purchases: "shop-purchases-link",
} as const;

export default function ShopRoute({ token }: { token: string }): ReactElement {
  // R3211000: the last answer of each spend, held for the panels that show it.
  const [bought, setBought] = useState<BoughtPackResponse | null>(null);
  // R10042000: the balance a cosmetic purchase left, which every panel's wallet shows.
  const [balance, setBalance] = useState<WalletResponse | null>(null);
  const [opened, setOpened] = useState<OpenedPackResponse | null>(null);
  const [bars, setBars] = useState<OpeningBarsAnswer | null>(null);
  // How many times the tokens, and the cosmetic packs, were told to read what the answers did not carry.
  const [tokenReads, setTokenReads] = useState(0);
  const [settled, setSettled] = useState(0);
  // How many times what the account owns changed, and how many of those the offers were told of.
  const [ownedChanges, setOwnedChanges] = useState(0);
  const [offersTold, setOffersTold] = useState(0);
  // Whether a card pack was opened and its scene has not closed yet: leaving then still owes the ledger its read.
  const unsettled = useRef(false);
  useEffect(
    () => () => {
      if (unsettled.current) forgetOwnedCosmetics();
    },
    [],
  );
  const onOpened = (answer: OpenedPackResponse): void => {
    setOpened(answer);
    setBars(answer.bars);
    unsettled.current = true;
  };
  // The one batch of reads, when the scene closes, whatever it opened: what no answer carries (the held
  // tokens, the cosmetic packs and the chase choice's inputs), and the account's owned cosmetics, which
  // an opening may have granted, per-card or account.
  const onSceneClosed = (): void => {
    unsettled.current = false;
    forgetOwnedCosmetics();
    setTokenReads((before) => before + 1);
    setSettled((before) => before + 1);
    setOwnedChanges((before) => before + 1);
  };
  // A cosmetic pack has no scene: its answer folds its bars, and the tokens it paid are read once after it.
  const onCosmeticChanged = (answer?: OpenedCosmeticPackResponse): void => {
    forgetOwnedCosmetics();
    setOwnedChanges((before) => before + 1);
    if (answer === undefined) return;
    setBars(answer.bars);
    setTokenReads((before) => before + 1);
  };
  // R10042000: a held cosmetic pack is one of the token picker's counts too.
  const onCosmeticPacksBought = ({ jlore }: WalletResponse): void => {
    setBalance({ jlore });
    setTokenReads((before) => before + 1);
  };
  // R10042001, R10042002: what was bought by name is owned now, which the cosmetic packs' chase choice reads.
  const onCosmeticsBought = ({ jlore }: WalletResponse): void => {
    setBalance({ jlore });
    forgetOwnedCosmetics();
    setSettled((before) => before + 1);
  };
  const category: ShopCategory = shopCategoryOf(useSearch());
  // R3211000: an opening reads no more than it did, so the offers read again only once their section shows.
  if (category === "featured" && offersTold !== ownedChanges) setOffersTold(ownedChanges);
  return (
    <div className="app-shell app-shell--wide shop-storefront one-screen" data-testid={shopTestid.screen}>
      <StorefrontTopBar token={token} />
      <StorefrontNav
        category={category}
        panels={{
          featured: (
            <>
              <FeaturedHero token={token} bought={bought} balance={balance} onBought={setBought} />
              <CosmeticOffers token={token} revision={offersTold} onBought={onCosmeticsBought} />
            </>
          ),
          packs: (
            <>
              {/* R10187000: the tray over the rows, which run to several screens: the badge and Open now lead to it. */}
              <PackOpening token={token} bought={bought} onChanged={onOpened} onClosed={onSceneClosed} />
              <Shop token={token} bought={bought} balance={balance} opened={opened} onChanged={setBought} />
            </>
          ),
          cosmetics: <CosmeticPacks token={token} settled={settled} onChanged={onCosmeticChanged} onBought={onCosmeticPacksBought} />,
          tokens: <TokenPicker token={token} revision={tokenReads} opening={bars} />,
        }}
      />
      {/* R1665000: the odds and the pity are on their own page, not in the panels above. A link in
          running text, exempt from the tap-area measure (R2122000), as it was in the tavern frame. */}
      <footer className="storefront-foot">
        <p>
          <a href={paths.purchases} data-testid={shopRouteTestid.purchases} onClick={followInApp(paths.purchases)}>
            {t("Odds & pity")}
          </a>
        </p>
      </footer>
    </div>
  );
}
