// Open deck sidebar: count, curve, tiles, comparison, verdict and actions (https://github.com/Jlore-Studios/JackiOh/blob/6d2a8ce687c8b72771ce77d1dd2c4516ea3f955f/docs/polish/6-cards.md,
// Surface D; SPEC §9.4, R250–R251). Tile order is display-only; the deck's order is saved. R251
// conflicts are marked, never removed for the player; a card the validator's verdict names (L3, L5,
// L6) wears the same flag, with the verdict's words. On phones the list folds but stays mounted
// (deckbuilder.css). Tiles support preview, inspect, and keyboard detail view (I, the context-menu
// key or Shift+F10).
//
// R1956000: a tile is the viewer's own copy below the deck builder's `OwnCopy`, unless the collection
// says the card is unowned, and its art strip wears the foil that copy wears (deckbuilder.css).

import { useId, useLayoutEffect, useMemo, useRef, useState, type ReactElement, type ReactNode, type RefObject } from "react";

import type { CardDef } from "@jackioh/shared";
import type { CatalogSnapshot, Collection, LoadoutError } from "@jackioh/validator";

import { CardArt, isInspectKey, useInspectTrigger, type FaceModel } from "../../cards/index.ts";
import { faceModelIn } from "../faces.ts";
import { cosmeticAttributes, useCosmeticAppearance } from "../../cards/cosmetics.ts";
import { useOwnCopy } from "../../cards/fullArt.ts";
import { readerName } from "../../cards/chinese.ts";
import { formatNumber, t, useLocale } from "../../i18n/i18n.ts";
import { ariaKeyshortcuts, SHORTCUTS } from "../../shortcuts/shortcuts.ts";
import { useToastClearance } from "../../toast/Toast.tsx";
import { DECK_SIZE } from "./deckSize.ts";
import { deckListOrder, tileCost } from "./filters.ts";
import ClassCounts from "./ClassCounts.tsx";
import ManaCurve from "./ManaCurve.tsx";
import { DB_SIDEBAR, DECK_CARDS, DECK_COUNT, DECK_DROP, DECK_FOLD, deckCardId } from "./testids.ts";
import type { Holder } from "./workshop.ts";

type DeckSidebarProps = {
  deckName: string;
  cards: readonly string[];
  catalog: CatalogSnapshot;
  /** R1956000: null when the collection could not be read, and absent where there is none: then no tile is unowned. */
  collection?: Collection | null;
  conflicts: ReadonlyMap<string, Holder>;
  /** The verdict's first error naming each card (DeckEditor's `cardIssues`), shown on its tile. */
  issues: ReadonlyMap<string, LoadoutError>;
  head: ReactNode;
  onRemove: (cardId: string) => void;
  onInspect: (cardId: string) => void;
  children?: ReactNode;
};

const FULL_PERCENT = 100;

const EDGE_SLACK_PX = 1;

/** Marks hidden deck-list ends for CSS fades. Hidden panels and jsdom report `none`. */
function useScrollEdges(ref: RefObject<HTMLElement | null>, count: number): void {
  useLayoutEffect(() => {
    const element = ref.current;
    if (element === null) return undefined;
    const update = (): void => {
      const hidden = element.scrollHeight - element.clientHeight;
      const top = element.scrollTop > EDGE_SLACK_PX;
      const bottom = element.scrollTop < hidden - EDGE_SLACK_PX;
      const more = top && bottom ? "both" : top ? "top" : bottom ? "bottom" : "none";
      if (element.dataset.more !== more) element.dataset.more = more;
    };
    update();
    element.addEventListener("scroll", update, { passive: true });
    const observer = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(update);
    observer?.observe(element);
    return () => {
      element.removeEventListener("scroll", update);
      observer?.disconnect();
    };
  }, [ref, count]);
}

/** Duplicate-safe keys keep existing tiles mounted so only inserted tiles replay their entrance. */
function tileKeys(ordered: readonly string[]): [string, string][] {
  const seen = new Map<string, number>();
  return ordered.map((cardId) => {
    const copy = seen.get(cardId) ?? 0;
    seen.set(cardId, copy + 1);
    return [cardId, `${cardId}:${String(copy)}`];
  });
}

type DeckTileProps = {
  deckName: string;
  cardId: string;
  def: CardDef | undefined;
  /** R1956000: false when the collection says the viewer does not own the card. */
  owned: boolean;
  conflict: Holder | undefined;
  issue: LoadoutError | undefined;
  onRemove: (cardId: string) => void;
  onInspect: (cardId: string) => void;
};

export { isInspectKey };

/**
 * R1956000: a tile's art strip, carrying the cosmetics the viewer's own copy of the card wears when
 * `worn`. A strip has no frame and no paper, so only its foil shows (deckbuilder.css), and it never
 * takes a moving foil's slot.
 */
function TileArt({ face, def, worn }: { face: FaceModel; def: CardDef; worn: boolean }): ReactElement {
  const appearance = useCosmeticAppearance(face, worn);
  const cosmetics = cosmeticAttributes(appearance, false);
  return (
    <span className="db-tile-art" {...cosmetics}>
      <CardArt defId={face.defId} radiant={false} tags={def.tags} type={def.type} shape="strip" />
    </span>
  );
}

function DeckTile({ deckName, cardId, def, owned, conflict, issue, onRemove, onInspect }: DeckTileProps): ReactElement {
  const locale = useLocale();
  const worn = useOwnCopy() && owned;
  const name = def === undefined ? cardId : readerName(def);
  const face = useMemo(
    () => (def === undefined ? null : faceModelIn({ defId: cardId, def, radiant: false }, locale)),
    [cardId, def, locale],
  );
  const inspect = useInspectTrigger(face === null ? null : { key: deckCardId(cardId), face }, {
    onContextMenu: () => {
      onInspect(cardId);
    },
    keyHint: SHORTCUTS.inspect,
    // R8685000: I on the hovered tile opens its detail, as it does from the focused tile.
    onKeyInspect: def === undefined ? undefined : () => {
      onInspect(cardId);
    },
  });
  const problem = issue === undefined ? undefined : t(issue.message);
  const label =
    conflict === undefined
      ? problem === undefined
        ? t("Remove {name} from {deck}", { name, deck: deckName })
        : t("Remove {name} from {deck}: {problem}", { name, deck: deckName, problem })
      : problem === undefined
        ? t("Remove {name} from {deck} (also in {other})", { name, deck: deckName, other: conflict.name })
        : t("Remove {name} from {deck} (also in {other}): {problem}", { name, deck: deckName, other: conflict.name, problem });
  const title =
    conflict === undefined
      ? problem
      : problem === undefined
        ? t("Also in {deck}", { deck: conflict.name })
        : t("Also in {deck}. {problem}", { deck: conflict.name, problem });

  return (
    <li>
      <button
        type="button"
        className="db-tile"
        data-testid={deckCardId(cardId)}
        data-card={cardId}
        data-rarity={def?.rarity}
        data-conflict={conflict === undefined ? undefined : "true"}
        data-conflict-with={conflict?.name}
        data-issue={issue?.rule}
        aria-label={label}
        title={title}
        aria-keyshortcuts={ariaKeyshortcuts(SHORTCUTS.inspect)}
        onClick={() => {
          onRemove(cardId);
        }}
        onKeyDown={(event) => {
          if (def === undefined || !isInspectKey(event)) return;
          event.preventDefault();
          onInspect(cardId);
        }}
        {...inspect.handlers}
      >
        <span className="db-tile-cost" data-digits={tileCost(def?.cost).length >= 3 ? "3" : undefined}>
          {tileCost(def?.cost)}
        </span>
        <span className="db-tile-name">{name}</span>
        {def === undefined || face === null ? (
          <span className="db-tile-art" />
        ) : (
          <TileArt face={face} def={def} worn={worn} />
        )}
        {conflict === undefined && issue === undefined ? null : <span className="db-tile-flag" aria-hidden="true" />}
        <span className="db-tile-pip" data-rarity={def?.rarity} aria-hidden="true" />
      </button>
      {inspect.overlay}
    </li>
  );
}

export default function DeckSidebar(props: DeckSidebarProps): ReactElement {
  const locale = useLocale();
  const { deckName, cards, catalog, collection, conflicts, issues, head, onRemove, onInspect, children } = props;
  const [listOpen, setListOpen] = useState(false);
  const ordered = useMemo(() => deckListOrder(cards, catalog, locale), [cards, catalog, locale]);
  const full = cards.length >= DECK_SIZE;
  const list = useRef<HTMLUListElement>(null);
  useScrollEdges(list, cards.length);
  const listId = useId();
  // R7325000: on a computer the toasts' stack sits beside the deck, over the pool, never over its actions.
  const clearOfToasts = useToastClearance("end");

  return (
    <aside className="db-sidebar" data-testid={DB_SIDEBAR} aria-label={deckName} ref={clearOfToasts}>
      {head}
      <section
        className="db-deck"
        aria-label={t("Cards in {deck}", { deck: deckName })}
        data-testid={DECK_DROP}
        data-list-open={listOpen ? "true" : "false"}
      >
        <header className="db-deck-head">
          <span className="db-deck-title">{t("Cards")}</span>
          <span
            className="db-deck-size"
            data-testid={DECK_COUNT}
            data-count={String(cards.length)}
            data-deck-size={String(DECK_SIZE)}
            data-full={full ? "true" : "false"}
          >
            {`${formatNumber(cards.length)}/${formatNumber(DECK_SIZE)}`}
          </span>
          {cards.length === 0 ? null : (
            <button
              type="button"
              className="db-deck-fold"
              data-testid={DECK_FOLD}
              aria-expanded={listOpen}
              aria-controls={listId}
              onClick={() => {
                setListOpen((open) => !open);
              }}
            >
              {listOpen ? t("Hide list") : t("Show list")}
            </button>
          )}
          {/* How full the deck is, at a glance. Drawn only: the count beside it is the number. */}
          <span className="db-deck-meter" data-full={full ? "true" : "false"} aria-hidden="true">
            <span
              className="db-deck-meter-fill"
              style={{ width: `${String(Math.min(1, cards.length / DECK_SIZE) * FULL_PERCENT)}%` }}
            />
          </span>
        </header>
        <ManaCurve cardIds={cards} catalog={catalog} />
        <ClassCounts cardIds={cards} />
        <ul ref={list} id={listId} className="db-deck-list" data-testid={DECK_CARDS}>
          {tileKeys(ordered).map(([cardId, key]) => (
            <DeckTile
              key={key}
              deckName={deckName}
              cardId={cardId}
              def={catalog.cards[cardId]}
              owned={collection === null || collection === undefined || (collection[cardId] ?? 0) > 0}
              conflict={conflicts.get(cardId)}
              issue={issues.get(cardId)}
              onRemove={onRemove}
              onInspect={onInspect}
            />
          ))}
        </ul>
        {cards.length === 0 ? (
          <p className="db-deck-hint">{t("Tap + on a card in the pool, or drag it here, to add it.")}</p>
        ) : null}
      </section>

      {children}
    </aside>
  );
}
