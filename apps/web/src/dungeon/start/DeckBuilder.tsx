// The start screen's deck builder: the workshop's browse pane (`game/deckbuilder/CardBrowser.tsx`) limited to the run's
// unlocked cards, beside the 10-card deck and its slots meter. Presentation only (rule 7): the meter is the run's own
// fill (`runSlotFill`, R5737000), and `runCheckSetup` judges the setup, its refusal shown word for word.

import { useId, useMemo, useState, type ReactElement } from "react";

import { CATALOG } from "@jackioh/cards";
import type { RunPoolCard } from "@jackioh/run";
import type { CardDefs } from "@jackioh/shared";
import type { CatalogSnapshot } from "@jackioh/validator";

import { CardDefsProvider, faceModel } from "../../cards/index.ts";
import { useInspectTrigger } from "../../cards/inspect/useInspectTrigger.tsx";
import CardBrowser from "../../game/deckbuilder/CardBrowser.tsx";
import {
  DEFAULT_FILTER,
  DEFAULT_SORT,
  matchesFilter,
  searchTerms,
  sortPool,
  type PoolFilter,
  type PoolSort,
} from "../../game/deckbuilder/filters.ts";
import { formatNumber, t } from "../../i18n/i18n.ts";
import { dungeonTestid } from "../testids.ts";
import { PoolFace } from "./PoolFace.tsx";

export type DeckBuilderProps = {
  /** In the pool's order. */
  offered: readonly RunPoolCard[];
  picked: readonly string[];
  onToggle: (id: string) => void;
  /** From the lowest. */
  slots: readonly number[];
  /** R5737000: `runSlotFill` of the picks, from the lowest. */
  filled: readonly number[];
  /** `RUN_STARTER_SIZE` */
  starterSize: number;
};

/** DR3: from the lowest, `RUN_SLOT_LADDER`'s columns. */
export const SLOT_IDS = ["Common", "Rare", "Epic", "Legendary", "Mythic", "Anything"] as const;

export function slotName(column: number): string {
  switch (column) {
    case 0:
      return t("Common");
    case 1:
      return t("Rare");
    case 2:
      return t("Epic");
    case 3:
      return t("Legendary");
    case 4:
      return t("Mythic");
    default:
      return t("Anything");
  }
}

/**
 * One card of the deck: a click takes it out, and a hover or a held touch previews it (R2617000). The overlay sits
 * beside the button, whose click capture would otherwise hear the overlay's own clicks.
 */
function PickedCard({
  card,
  defs,
  onToggle,
}: {
  card: RunPoolCard;
  defs: CardDefs;
  onToggle: (id: string) => void;
}): ReactElement {
  const def = defs[card.id];
  const place = useId();
  const inspect = useInspectTrigger(
    def === undefined ? null : { key: `${place}-${card.id}`, face: faceModel({ defId: card.id, def, radiant: false }) },
  );
  return (
    <li>
      <button
        type="button"
        className="dungeon-card"
        aria-pressed="true"
        aria-label={card.name}
        data-testid={dungeonTestid.card(card.id)}
        onClick={() => {
          onToggle(card.id);
        }}
        {...inspect.handlers}
      >
        <PoolFace card={card} />
      </button>
      {/* The preview shows the cards the text names, which it looks up in the catalog. */}
      {inspect.overlay === null ? null : <CardDefsProvider defs={defs}>{inspect.overlay}</CardDefsProvider>}
    </li>
  );
}

export function DeckBuilder({ offered, picked, onToggle, slots, filled, starterSize }: DeckBuilderProps): ReactElement {
  const [filter, setFilter] = useState<PoolFilter>(DEFAULT_FILTER);
  const [sort, setSort] = useState<PoolSort>(DEFAULT_SORT);
  const [detailCardId, setDetailCardId] = useState<string | null>(null);

  // The bundled catalog, as the Almanac route reads it.
  const catalog = useMemo<CatalogSnapshot>(() => ({ version: "bundled", cards: CATALOG }), []);
  const pool = useMemo(() => {
    const terms = searchTerms(filter.search);
    const ids = offered
      .map((card) => card.id)
      .filter((id) => {
        const def = catalog.cards[id];
        return def !== undefined && matchesFilter(def, filter, terms);
      });
    return sortPool(ids, catalog, sort);
  }, [offered, catalog, filter, sort]);
  const byId = useMemo(() => new Map(offered.map((card) => [card.id, card])), [offered]);
  const detailCard = detailCardId === null ? undefined : byId.get(detailCardId);

  return (
    <section aria-label={t("Build your own")}>
      <h3>{t("Build your own")}</h3>
      <div className="dungeon-builder">
        {/* The workshop's scope: its button rules are scoped `.deckbuilder.app-shell`, and the
            dungeon's own rules below keep this wrapper off the viewport's height. */}
        <div className="dungeon-browser deckbuilder app-shell">
          <CardDefsProvider defs={catalog.cards}>
            <CardBrowser
              catalog={catalog}
              pool={pool}
              filter={filter}
              onFilter={setFilter}
              sort={sort}
              onSort={setSort}
              ownedControl={false}
              // #9905: the start pool holds the run's unlocked cards, so only the rows near the view mount (#2334, as #7190 does for the editor).
              virtual
              onInspect={setDetailCardId}
              detail={
                detailCard === undefined
                  ? null
                  : {
                      cardId: detailCard.id,
                      actions: (
                        <button
                          type="button"
                          className="button-secondary"
                          onClick={() => {
                            onToggle(detailCard.id);
                            setDetailCardId(null);
                          }}
                        >
                          {picked.includes(detailCard.id) ? t("Remove") : t("Add")}
                        </button>
                      ),
                    }
              }
              onCloseDetail={() => {
                setDetailCardId(null);
              }}
            />
          </CardDefsProvider>
        </div>
        <div className="dungeon-deck">
          <h4>{t("Your deck")}</h4>
          <p data-testid={dungeonTestid.chosenCount}>
            {t("Cards: {chosen} of {size}", { chosen: formatNumber(picked.length), size: formatNumber(starterSize) })}
          </p>
          <ul className="dungeon-cards" data-testid={dungeonTestid.deck}>
            {picked.map((id) => {
              const card = byId.get(id);
              return card === undefined ? null : (
                <PickedCard key={id} card={card} defs={catalog.cards} onToggle={onToggle} />
              );
            })}
          </ul>
          <ul className="dungeon-meter" data-testid={dungeonTestid.slotsMeter}>
            {/* A slot the level lacks shows only when a card the run cannot place counts on it. */}
            {slots.map((count, column) =>
              count === 0 && (filled[column] ?? 0) === 0 ? null : (
                <li key={column}>
                  {t("{slot} {filled} of {count}", {
                    slot: slotName(column),
                    filled: formatNumber(filled[column] ?? 0),
                    count: formatNumber(count),
                  })}
                </li>
              ),
            )}
          </ul>
        </div>
      </div>
    </section>
  );
}
