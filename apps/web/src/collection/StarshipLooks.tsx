// R3335000: the account's Starship looks as preview tiles: the look every Starship it launches wears, then a row per kind (hull design, livery, engine trail, piece skin), each tile the equipped look with its own pick in place. An owned tile equips through `writeCosmetics` (R633) with no request; ownership is `useOwnsAccountCosmetic`'s (R1833000). R3335002: every Starship cosmetic but the standards is earned only, so a locked tile says how it is earned (its Fleet track level, R3335001, or reaching Jlorious, R3335003) and offers no token. This decides nothing (rule 7).

import type { ReactElement } from "react";

import {
  STARSHIP_SLOT_KINDS,
  useCosmetics,
  useOwnsAccountCosmetic,
  wornStarshipLook,
  writeCosmetics,
  type StarshipLook,
  type StarshipSlotKind,
} from "../cards/cosmetics.ts";
import { t } from "../i18n/i18n.ts";
import { accountTiles, collectionTestid as T, cosmeticKindWords, type AccountTile } from "./collection.ts";
import { browseTiles, type CosmeticsBrowse } from "./cosmeticsBrowse.ts";
import { useEquipNotice } from "./equipNotice.ts";
import StarshipPreview from "./StarshipPreview.tsx";
import WardrobeTile from "./WardrobeTile.tsx";

import "../settings/settings.css";

function rowHint(kind: StarshipSlotKind): string {
  switch (kind) {
    case "starshipHull":
      return t("The shape of every Starship you launch, in place of the one its name gives it.");
    case "starshipLivery":
      return t("The colors of its hull.");
    case "starshipTrail":
      return t("The glow of its engines and the trail it leaves.");
    case "starshipPieceSkin":
      return t("The colors of every module it mounts.");
  }
}

function StarshipTile({ kind, tile, equipped }: { kind: StarshipSlotKind; tile: AccountTile; equipped: StarshipLook }): ReactElement {
  const { cosmetic, owned } = tile;
  // R6984000: the notice when the device refused to keep this tile's equip, with Try again.
  const kept = useEquipNotice(cosmetic.id);
  return (
    <WardrobeTile
      cosmetic={cosmetic}
      owned={owned}
      worn={equipped[kind] === cosmetic.id}
      className="collection-tile--starship"
      picture={
        <div className="collection-tile__starship" aria-hidden="true">
          <StarshipPreview look={{ ...equipped, [kind]: cosmetic.id }} />
        </div>
      }
      onPress={() => {
        writeCosmetics({ [kind]: cosmetic.id });
        kept.afterWrite();
      }}
      notice={kept.notice}
    />
  );
}

/** R3335000: the equipped Starship look and every kind's tiles; an unowned pick is equipped as its kind's default (R1833000). */
export default function StarshipLooks({ browse }: { browse?: CosmeticsBrowse }): ReactElement {
  const picks = useCosmetics();
  const owns = useOwnsAccountCosmetic();
  const equipped = wornStarshipLook(true, picks, null, owns);
  return (
    <div className="collection-starship-looks" data-testid={T.starshipLooks}>
      <div className="collection-starship-equipped" data-testid={T.starshipEquipped}>
        <StarshipPreview look={equipped} />
      </div>
      {STARSHIP_SLOT_KINDS.map((kind) => {
        const all = accountTiles(kind, owns);
        // Issue #3734: a row the Cosmetics tab's browse leaves empty is not drawn.
        const tiles = browse === undefined ? all : browseTiles(all, browse);
        return tiles.length === 0 ? null : (
          <section key={kind} className="collection-tiles" data-testid={T.tiles(kind)} aria-label={cosmeticKindWords(kind)}>
            <h3 className="collection-tiles__title">{cosmeticKindWords(kind)}</h3>
            <p className="settings-hint">{rowHint(kind)}</p>
            <ul className="collection-tiles__list">
              {tiles.map((tile) => (
                <StarshipTile key={tile.cosmetic.id} kind={kind} tile={tile} equipped={equipped} />
              ))}
            </ul>
          </section>
        );
      })}
    </div>
  );
}
