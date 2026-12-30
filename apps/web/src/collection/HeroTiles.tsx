// The heroes as preview tiles (R10040000, R10040001, R10040002): every one there is, owned or not, each opening a
// preview with the portrait large, its entrance and its five voice lines, so a player sees a hero before spending on it.
// An owned hero's star, or its preview, marks it as a favorite, one of several (R10043000), or lets it go; a locked one's
// preview says how it is got and offers a held token, as AccountCosmeticTiles does. This decides nothing (CLAUDE.md rule 7).

import { useState, type ReactElement } from "react";

import type { PortraitId } from "@jackioh/shared";

import { cosmeticName } from "../cards/cosmeticNames.ts";
import { useOwnsAccountCosmetic, writeCosmetics } from "../cards/cosmetics.ts";
import { portraitOfCosmetic } from "../emotes/portraitCosmetic.ts";
import { PortraitArt } from "../emotes/PortraitArt.tsx";
import { t } from "../i18n/i18n.ts";
import { collectionTestid as T, wardrobeTiles, type AccountTile } from "./collection.ts";
import { CosmeticFullView } from "./CosmeticFullView.tsx";
import { HeroControls, HeroPicture } from "./CosmeticPreview.tsx";
import { browseTiles, type CosmeticsBrowse } from "./cosmeticsBrowse.ts";
import { useEquipNotice } from "./equipNotice.ts";
import WardrobeTile from "./WardrobeTile.tsx";
import { useNewMark, useWearing } from "./wardrobeWear.ts";

import "../settings/settings.css";

type HeroTile = AccountTile & { portrait: PortraitId };

/** What a preview does: the favorite, beside the entrance and the five lines (CosmeticPreview.tsx). */
function TileControls({ tile, onEntrance }: { tile: HeroTile; onEntrance: () => void }): ReactElement {
  const { cosmetic, owned, portrait } = tile;
  const { worn, only, mark } = useFavoriteHeroes();
  const favorite = worn.includes(cosmetic.id);
  // R6984000: the notice when the device refused to keep the pick, with Try again.
  const kept = useEquipNotice(cosmetic.id);
  return (
    <HeroControls
      portrait={portrait}
      onEntrance={onEntrance}
      action={
        owned ? (
          <>
            <button
              type="button"
              data-testid={T.heroFavorite}
              aria-pressed={favorite}
              onClick={() => {
                mark(cosmetic.id);
                kept.afterWrite();
              }}
            >
              {favorite ? (worn.length > 1 ? t("One of your favorites") : t("Your favorite")) : t("Make favorite")}
            </button>
            {worn.some((id) => id !== cosmetic.id) ? (
              <button
                type="button"
                data-testid={T.heroOnly}
                onClick={() => {
                  only(cosmetic.id);
                  kept.afterWrite();
                }}
              >
                {t("Always bring this one")}
              </button>
            ) : null}
          </>
        ) : null
      }
      notice={kept.notice}
    />
  );
}

/** The heroes a deck with none of its own may bring (R10040000, R10043000). Outside the wardrobe there is one, and marking another replaces it. */
function useFavoriteHeroes(): { worn: readonly string[]; only: (id: string) => void; mark: (id: string) => void } {
  const { worn, only, toggle } = useWearing("portrait");
  return {
    worn,
    only,
    mark:
      toggle ??
      ((id) => {
        writeCosmetics({ portrait: worn.includes(id) ? null : id });
      }),
  };
}

export default function HeroTiles({ token = null, browse }: { token?: string | null; browse?: CosmeticsBrowse }): ReactElement {
  const owns = useOwnsAccountCosmetic();
  const { worn } = useFavoriteHeroes();
  const { toggle } = useWearing("portrait");
  const { isNew, seen } = useNewMark();
  const all = wardrobeTiles("portrait", owns);
  // A hero this client cannot draw (a newer server's) is no tile.
  const drawn = (tiles: readonly AccountTile[]): HeroTile[] =>
    tiles.flatMap((tile) => {
      const portrait = portraitOfCosmetic(tile.cosmetic.id);
      return portrait === null ? [] : [{ ...tile, portrait }];
    });
  const [previewing, setPreviewing] = useState<PortraitId | null>(null);
  // Each press of Play entrance is a new one, so a second press starts it over.
  const [entrance, setEntrance] = useState(0);
  const preview = (portrait: PortraitId): void => {
    setEntrance(0);
    setPreviewing(portrait);
  };
  const shown = drawn(all).find(({ portrait }) => portrait === previewing) ?? null;
  const tiles = drawn(browse === undefined ? all : browseTiles(all, browse));
  return (
    <>
      <section className="collection-tiles" data-testid={T.tiles("portrait")} aria-label={t("Heroes")}>
        <ul className="collection-tiles__list">
          {tiles.map(({ cosmetic, owned, portrait }) => (
            <WardrobeTile
              key={portrait}
              cosmetic={cosmetic}
              owned={owned}
              worn={worn.includes(cosmetic.id)}
              wornWords={t("Favorite")}
              picture={
                <span className="hero-tile-portrait" aria-hidden="true">
                  <PortraitArt portrait={portrait} still />
                </span>
              }
              label={t("Look at {name}", { name: cosmeticName(cosmetic.id) })}
              picks={false}
              isNew={isNew(cosmetic.id)}
              onPress={() => {
                preview(portrait);
              }}
              onPreview={() => {
                preview(portrait);
              }}
              star={
                toggle === null
                  ? null
                  : {
                      on: worn.includes(cosmetic.id),
                      onPress: () => {
                        toggle(cosmetic.id);
                        seen(cosmetic.id);
                      },
                    }
              }
            />
          ))}
        </ul>
      </section>
      {shown === null ? null : (
        <CosmeticFullView
          cosmetic={shown.cosmetic}
          owned={shown.owned}
          token={token}
          picture={<HeroPicture portrait={shown.portrait} entrance={entrance} />}
          controls={
            <TileControls
              key={shown.portrait}
              tile={shown}
              onEntrance={() => {
                setEntrance((played) => played + 1);
              }}
            />
          }
          onClose={() => {
            setPreviewing(null);
          }}
        />
      )}
    </>
  );
}
