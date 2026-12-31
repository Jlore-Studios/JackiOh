// The account's playmats, backdrops and card backs as preview tiles (#1662, R1655000, R1579000, part of #1651), which its
// own side wears. An owned tile's press wears that one every game, through `writeCosmetics` (R633); its star marks it as one
// of several favorites (R10043000), in the wardrobe. Ownership is `GET /api/cosmetics` through main.tsx's
// `AccountCosmeticsOwned` (R1833000), else every tile is owned. A locked tile's press, or a hold on any, opens the full view,
// which says how it is got and offers a held token (R1953001, R2730000). This decides nothing (CLAUDE.md rule 7). Particles
// move only on the equipped, hovered or focused tile.

import { useState, type ReactElement } from "react";

import { CardBack } from "../cards/index.ts";
import { DECK_SLOT_KINDS, useOwnsAccountCosmetic, type CosmeticId, type DeckSlotKind } from "../cards/cosmetics.ts";
import { t } from "../i18n/i18n.ts";
import { accountTiles, collectionTestid as T, cosmeticKindWords, type AccountTile } from "./collection.ts";
import { MiniBoard } from "./CosmeticLook.tsx";
import { CosmeticFullView } from "./CosmeticFullView.tsx";
import { browseTiles, type CosmeticsBrowse } from "./cosmeticsBrowse.ts";
import { useEquipNotice } from "./equipNotice.ts";
import WardrobeTile from "./WardrobeTile.tsx";
import { useNewMark, useShownSlots, useWearing } from "./wardrobeWear.ts";

import "../game/table.css";
import "../settings/settings.css";

const HINTS: Readonly<Record<DeckSlotKind, string>> = {
  table: "The playmat on your side. A deck can pick its own.",
  field: "The backdrop behind your side. Reduce motion holds it still.",
  cardBack: "The back of your own face-down cards and your deck.",
};

/** A playmat or backdrop on a board with the rest of `slots`, or a card back. */
export function SlotPicture({ kind, id, slots }: { kind: DeckSlotKind; id: CosmeticId; slots: Record<DeckSlotKind, CosmeticId> }): ReactElement {
  if (kind === "cardBack") {
    return (
      <div className="collection-tile__back" aria-hidden="true">
        <CardBack back={id} />
      </div>
    );
  }
  return <MiniBoard table={kind === "table" ? id : slots.table} field={kind === "field" ? id : slots.field} />;
}

function Tile({ kind, tile, onPreview }: { kind: DeckSlotKind; tile: AccountTile; onPreview: (tile: AccountTile) => void }): ReactElement {
  const { cosmetic, owned } = tile;
  const { worn, only, toggle } = useWearing(kind);
  const { isNew, seen } = useNewMark();
  const slots = useShownSlots();
  // R6984000: the notice when the device refused to keep this tile's equip, with Try again.
  const kept = useEquipNotice(cosmetic.id);
  const press = (wear: (id: string) => void) => (): void => {
    wear(cosmetic.id);
    seen(cosmetic.id);
    kept.afterWrite();
  };
  return (
    <WardrobeTile
      cosmetic={cosmetic}
      owned={owned}
      worn={worn.includes(cosmetic.id)}
      picture={<SlotPicture kind={kind} id={cosmetic.id} slots={slots} />}
      isNew={isNew(cosmetic.id)}
      onPress={press(only)}
      onPreview={() => {
        onPreview(tile);
      }}
      star={toggle === null ? null : { on: worn.includes(cosmetic.id), onPress: press(toggle) }}
      notice={kept.notice}
    />
  );
}

/** R1297000, R1655000: the account's picks, which a deck's own pick beats. R1833000: an unowned pick is worn as its kind's default. */
export default function AccountCosmeticTiles({
  token = null,
  browse,
  kinds = DECK_SLOT_KINDS,
}: {
  /** Reads the held tokens a locked one's full view offers. */
  token?: string | null;
  /** Issue #3734: the Cosmetics tab's search, rarity chips, view and sort; every tile without it. */
  browse?: CosmeticsBrowse;
  kinds?: readonly DeckSlotKind[];
}): ReactElement {
  const owns = useOwnsAccountCosmetic();
  const slots = useShownSlots();
  const [previewing, setPreviewing] = useState<{ kind: DeckSlotKind; tile: AccountTile } | null>(null);
  return (
    <>
      {kinds.map((kind) => {
        const all = accountTiles(kind, owns);
        const tiles = browse === undefined ? all : browseTiles(all, browse);
        // A row the browse leaves empty is not drawn.
        return tiles.length === 0 ? null : (
          <section key={kind} className="collection-tiles" data-testid={T.tiles(kind)} aria-label={cosmeticKindWords(kind)}>
            <h3 className="collection-tiles__title">{cosmeticKindWords(kind)}</h3>
            <p className="settings-hint">{t(HINTS[kind])}</p>
            <ul className="collection-tiles__list">
              {tiles.map((tile) => (
                <Tile
                  key={tile.cosmetic.id}
                  kind={kind}
                  tile={tile}
                  onPreview={(shown) => {
                    setPreviewing({ kind, tile: shown });
                  }}
                />
              ))}
            </ul>
          </section>
        );
      })}
      {previewing === null ? null : (
        <CosmeticFullView
          cosmetic={previewing.tile.cosmetic}
          owned={owns(previewing.tile.cosmetic.id)}
          token={token}
          picture={<SlotPicture kind={previewing.kind} id={previewing.tile.cosmetic.id} slots={slots} />}
          onClose={() => {
            setPreviewing(null);
          }}
        />
      )}
    </>
  );
}
