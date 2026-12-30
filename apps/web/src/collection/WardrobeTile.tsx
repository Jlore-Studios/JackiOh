// One cosmetic as a tile (R10043002), alike in every tab of the wardrobe and in the deck builder: its picture, its name, its
// rarity, how a locked one is got, a mark while it is new, and a star where several may be favorites. A press is what the
// caller says; a hold or the inspect key looks at it (R2730000). This decides nothing (CLAUDE.md rule 7).

import type { ReactElement, ReactNode } from "react";

import { INSPECT_KEY_SHORTCUT } from "../cards/index.ts";
import { cosmeticName } from "../cards/cosmeticNames.ts";
import { earnedOnly, type Cosmetic } from "../cards/cosmetics.ts";
import { t } from "../i18n/i18n.ts";
import { Icon } from "../icons/Icon.tsx";
import { followInApp } from "../routes/nav.tsx";
import { shopPath } from "../shop/storefront.ts";
import { collectionTestid as T, earnWords, howToGet } from "./collection.ts";
import { usePreviewHold } from "./ItemPreview.tsx";

import "./collection.css";
import "./wardrobe.css";

const NOTHING_TO_SHOW = (): void => undefined;

export type WardrobeTileProps = {
  cosmetic: Cosmetic;
  owned: boolean;
  worn: boolean;
  picture: ReactElement;
  /** Its button's words, where they are more than its name. */
  label?: string;
  /** Whether the press picks it (a toggle) or only opens something. */
  picks?: boolean;
  /** What a worn one says under its name. */
  wornWords?: string | null;
  isNew?: boolean;
  className?: string;
  onPress: () => void;
  onPreview?: () => void;
  star?: { on: boolean; onPress: () => void } | null;
  notice?: ReactNode;
};

export default function WardrobeTile({
  cosmetic,
  owned,
  worn,
  picture,
  label,
  picks = true,
  wornWords = null,
  isNew = false,
  className,
  onPress,
  onPreview,
  star = null,
  notice = null,
}: WardrobeTileProps): ReactElement {
  const name = cosmeticName(cosmetic.id);
  const hold = usePreviewHold(`tile-${cosmetic.id}`, onPreview ?? NOTHING_TO_SHOW);
  const pressPicks = picks && owned;
  return (
    <li
      className={className === undefined ? "collection-tile" : `collection-tile ${className}`}
      data-testid={T.tile(cosmetic.id)}
      data-owned={String(owned)}
      data-equipped={String(worn)}
      data-rarity={cosmetic.rarity}
    >
      {picture}
      <span className="collection-tile__name">{name}</span>
      <span className="collection-tile__rarity">{t(cosmetic.rarity)}</span>
      {owned ? (
        worn && wornWords !== null ? <span className="collection-tile__lock">{wornWords}</span> : null
      ) : (
        // R3335002: an earned-only one says how it is earned.
        <span className="collection-tile__lock" data-testid={T.tileEarn(cosmetic.id)}>
          {earnWords(cosmetic) ?? t("Locked")}
        </span>
      )}
      <button
        type="button"
        className="collection-tile__button"
        aria-label={label ?? (owned ? name : t("{name}, locked", { name }))}
        aria-pressed={pressPicks ? worn : undefined}
        aria-haspopup={pressPicks || onPreview === undefined ? undefined : "dialog"}
        aria-disabled={owned || onPreview !== undefined ? undefined : true}
        aria-keyshortcuts={onPreview === undefined ? undefined : INSPECT_KEY_SHORTCUT}
        {...(onPreview === undefined ? {} : hold)}
        onClick={() => {
          if (owned) onPress();
          else onPreview?.();
        }}
      />
      {isNew ? (
        <span className="collection-card__new collection-tile__new" data-testid={T.newMark(cosmetic.id)}>
          {t("New")}
        </span>
      ) : null}
      {owned && star !== null ? (
        <button
          type="button"
          className="button-secondary collection-tile__star"
          data-testid={T.tileStar(cosmetic.id)}
          aria-label={t("{name}: favorite", { name })}
          aria-pressed={star.on}
          onClick={star.onPress}
        >
          <Icon name="star" />
        </button>
      ) : null}
      {notice}
    </li>
  );
}

/** What the full view of a locked one adds: how to get it, and the way to the Shop for one its packs hold. */
export function HowToGet({ cosmetic }: { cosmetic: Cosmetic }): ReactElement | null {
  const words = howToGet(cosmetic);
  if (words === null) return null;
  return (
    <>
      <p className="collection-preview__meta" data-testid={T.howToGet}>
        {words}
      </p>
      {earnedOnly(cosmetic) ? null : (
        <a className="button-secondary" href={shopPath("cosmetics")} data-testid={T.shopLink} onClick={followInApp(shopPath("cosmetics"))}>
          {t("See it in the Shop")}
        </a>
      )}
    </>
  );
}
