// R10042002: the hero bundles, a tile each: its pieces, what the ones the account lacks cost together and what they
// cost by name, or its owned mark once it has them all. `BundlePieces` is the opened bundle's body: every piece, and
// the one pressed looked at whole, the picture and the frame on each other. Every number is the answer's (rule 7).

import { useState, type ReactElement } from "react";

import { CATALOG } from "@jackioh/cards";
import { PORTRAITS } from "@jackioh/shared";

import { readerName } from "../cards/chinese.ts";
import { cosmeticName } from "../cards/cosmeticNames.ts";
import { CosmeticPreview } from "../collection/CosmeticPreview.tsx";
import JloreMark from "../economy/JloreMark.tsx";
import { portraitOfCosmetic } from "../emotes/portraitCosmetic.ts";
import { formatNumber, t } from "../i18n/i18n.ts";
import type { BundleQuote } from "../net/api.ts";
import { OfferArt } from "./FeaturedCosmetics.tsx";
import { offeredKindWords, rarityOf, shopTestid } from "./shop.ts";

/** The hero names the bundle, by its card's name: the cosmetic's own says "portrait". */
export function bundleName(bundle: BundleQuote): string {
  const id = bundle.pieces[0]?.cosmeticId ?? bundle.bundleId;
  const portrait = portraitOfCosmetic(id);
  const cardName = portrait === null ? undefined : PORTRAITS[portrait].cardName;
  const def = Object.values(CATALOG).find(({ name }) => name === cardName);
  return t("{hero} bundle", { hero: def === undefined ? cosmeticName(id) : readerName(def) });
}

export function ownedInFull(bundle: BundleQuote): boolean {
  return bundle.pieces.every((piece) => piece.owned);
}

export function BundlePieces({ bundle }: { bundle: BundleQuote }): ReactElement {
  const [shown, setShown] = useState(bundle.pieces[0]?.cosmeticId ?? null);
  const beside = {
    picture: bundle.pieces.find((piece) => piece.cosmeticId.startsWith("picture-"))?.cosmeticId,
    frame: bundle.pieces.find((piece) => piece.cosmeticId.startsWith("frame-"))?.cosmeticId,
  };
  return (
    <>
      <ul className="shop-bundle__pieces" aria-label={t("In this bundle")}>
        {bundle.pieces.map(({ cosmeticId, price, owned }) => (
          <li key={cosmeticId}>
            <button
              type="button"
              className="button-secondary button-toggle shop-bundle__piece"
              data-testid={shopTestid.offerPiece(cosmeticId)}
              data-owned={String(owned)}
              aria-pressed={shown === cosmeticId}
              onClick={() => {
                setShown(cosmeticId);
              }}
            >
              <span className="shop-offer__name">{cosmeticName(cosmeticId)}</span>
              <span className="shop-offer__kind">
                {offeredKindWords(cosmeticId)} · {owned ? t("Owned") : t("{price} Jlore", { price: formatNumber(price) })}
              </span>
            </button>
          </li>
        ))}
      </ul>
      {shown === null ? null : <CosmeticPreview key={shown} id={shown} beside={beside} />}
    </>
  );
}

export default function Bundles({ bundles, onOpen }: { bundles: readonly BundleQuote[]; onOpen: (bundleId: string) => void }): ReactElement {
  return (
    <section className="shop-section shop-offers" data-testid={shopTestid.bundles} aria-labelledby="shop-bundles-title">
      <h2 id="shop-bundles-title" className="shop-heading">
        {t("Hero bundles")}
      </h2>
      <p className="shop-offers__hint">{t("A piece you own already comes off the price.")}</p>
      <ul className="shop-offers__grid shop-offers__grid--bundles">
        {bundles.map((bundle) => {
          const full = ownedInFull(bundle);
          return (
            <li key={bundle.bundleId}>
              <button
                type="button"
                className="shop-offer shop-offer--bundle"
                data-testid={shopTestid.offer(bundle.bundleId)}
                data-rarity={rarityOf(bundle.pieces[0]?.cosmeticId ?? "") ?? undefined}
                data-owned={String(full)}
                aria-haspopup="dialog"
                onClick={() => {
                  onOpen(bundle.bundleId);
                }}
              >
                <span className="shop-bundle__art">
                  {bundle.pieces.map((piece) => (
                    <span key={piece.cosmeticId} className="shop-bundle__art-piece" data-owned={String(piece.owned)}>
                      <OfferArt id={piece.cosmeticId} />
                    </span>
                  ))}
                </span>
                <span className="shop-offer__name">{bundleName(bundle)}</span>
                {full ? (
                  <span className="shop-offer__owned" data-testid={shopTestid.offerOwned(bundle.bundleId)}>
                    {t("Owned")}
                  </span>
                ) : (
                  <>
                    <span className="shop-offer__kind" data-testid={shopTestid.offerApart(bundle.bundleId)}>
                      {t("{price} Jlore one by one", { price: formatNumber(bundle.apart) })}
                    </span>
                    <span className="shop-offer__price shop-plate" data-testid={shopTestid.offerPrice(bundle.bundleId)}>
                      <JloreMark />
                      {t("{price} Jlore", { price: formatNumber(bundle.price) })}
                    </span>
                  </>
                )}
              </button>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
