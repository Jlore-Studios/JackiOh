// R10042001: the featured section, a tile for each cosmetic the server features now, with its price or its owned mark
// and how long they all still stand. The items, the prices and the time left are the answer's (CLAUDE.md rule 7).

import type { ReactElement } from "react";

import { cosmeticName } from "../cards/cosmeticNames.ts";
import { CosmeticLook } from "../collection/CosmeticLook.tsx";
import { ProfileFace } from "../profile/ProfileFace.tsx";
import JloreMark from "../economy/JloreMark.tsx";
import { portraitOfCosmetic } from "../emotes/portraitCosmetic.ts";
import { PortraitArt } from "../emotes/PortraitArt.tsx";
import { useVisibleNow } from "../game/visibleNow.ts";
import { formatNumber, t } from "../i18n/i18n.ts";
import type { FeaturedItem } from "../net/api.ts";
import { RESET_REDRAW_MS, timeLeftShort } from "../resetClock.ts";
import { WhenEngineReady } from "../wasm/WhenEngineReady.tsx";
import { offeredKindWords, rarityOf, shopTestid } from "./shop.ts";

/** A cosmetic's picture on a tile, holding still: the preview is where it moves. */
export function OfferArt({ id }: { id: string }): ReactElement {
  const portrait = portraitOfCosmetic(id);
  const face = id.startsWith("picture-") ? { picture: id } : id.startsWith("frame-") ? { frame: id } : null;
  return (
    <span className="shop-offer__art" aria-hidden="true">
      {portrait !== null ? (
        <WhenEngineReady>{() => <PortraitArt portrait={portrait} still />}</WhenEngineReady>
      ) : face !== null ? (
        <ProfileFace face={face} size="header" still />
      ) : (
        <CosmeticLook id={id} cardId={null} />
      )}
    </span>
  );
}

/** Its own component, so the clock redraws the words and not the tiles. */
function EndsIn({ endsAt }: { endsAt: number }): ReactElement {
  const now = useVisibleNow(RESET_REDRAW_MS);
  return (
    <p className="shop-offers__ends" data-testid={shopTestid.endsIn}>
      {t("New ones in {time}", { time: timeLeftShort(endsAt - now) })}
    </p>
  );
}

export default function FeaturedCosmetics({
  items,
  endsAt,
  onOpen,
}: {
  items: readonly FeaturedItem[];
  /** When the items change, on this device's clock. */
  endsAt: number;
  onOpen: (cosmeticId: string) => void;
}): ReactElement {
  return (
    <section className="shop-section shop-offers" data-testid={shopTestid.featuredCosmetics} aria-labelledby="shop-featured-title">
      <div className="shop-offers__head">
        <h2 id="shop-featured-title" className="shop-heading">
          {t("Featured cosmetics")}
        </h2>
        <EndsIn endsAt={endsAt} />
      </div>
      <ul className="shop-offers__grid">
        {items.map(({ cosmeticId, price, owned }) => (
          <li key={cosmeticId}>
            <button
              type="button"
              className="shop-offer"
              data-testid={shopTestid.offer(cosmeticId)}
              data-rarity={rarityOf(cosmeticId) ?? undefined}
              data-owned={String(owned)}
              aria-haspopup="dialog"
              onClick={() => {
                onOpen(cosmeticId);
              }}
            >
              <OfferArt id={cosmeticId} />
              <span className="shop-offer__name">{cosmeticName(cosmeticId)}</span>
              <span className="shop-offer__kind">
                {offeredKindWords(cosmeticId)} · {t(rarityOf(cosmeticId) ?? "Epic")}
              </span>
              {owned ? (
                <span className="shop-offer__owned" data-testid={shopTestid.offerOwned(cosmeticId)}>
                  {t("Owned")}
                </span>
              ) : (
                <span className="shop-offer__price shop-plate" data-testid={shopTestid.offerPrice(cosmeticId)}>
                  <JloreMark />
                  {t("{price} Jlore", { price: formatNumber(price) })}
                </span>
              )}
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}
