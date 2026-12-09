// The card pool as a grid of full cards (https://github.com/Jlore-Studios/JackiOh/blob/6d2a8ce687c8b72771ce77d1dd2c4516ea3f955f/docs/polish/6-cards.md, Surface D). Every entry is a `div.db-item`
// holding the card, `card-pool-<id>` (`data-held-by` when a compared deck holds it, R251: a card is its
// catalog id, so one copy per trio), and `db-add-<id>`, the "+" that adds it in one tap. A click, right-click
// or long-press opens the detail view ("Add to <deck>"). A resting mouse opens a preview only on a card whose
// face prints less than its whole text (#1017), or (R3838001) below an `AlwaysFullText` any card with words. The face is decoration to a screen reader. READ-ONLY, for the
// Card Almanac (R630): given none of the deck editor's props, no "+", no drag (DeckDrag.tsx), no `data-*` or `aria-disabled`.
// R1956000: a card the viewer owns is drawn as their own copy with their picks (R1655000's foil, finish,
// border, full art): below the deck builder's `OwnCopy` every card the collection does not say is unowned,
// in a read-only grid the cards `own` names. #2266: the Almanac draws ~700 cards, so each is memoized
// (`PoolCard`). #2334: a `virtual` grid mounts only rows near the view (poolWindow.ts, usePoolWindow.ts), its row
// tracks keep the rest's height, and cards just past the view mount so every card is reachable by Tab.
// Find-in-page sees only mounted cards; a page with no layout (a test's jsdom) draws every card.

import {
  memo,
  useContext,
  useDeferredValue,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type ReactElement,
  type ReactNode,
} from "react";

import type { CardDef, SetName } from "@jackioh/shared";
import type { CatalogSnapshot, Collection } from "@jackioh/validator";

import {
  CardFace,
  TermTips,
  useCanOpenFullScreen,
  openFullScreenArt,
  showsFullText,
  useAlwaysFullText,
  useInspectTrigger,
} from "../../cards/index.ts";
import { faceModelIn } from "../faces.ts";
import { OwnershipContext, type CardOwnership } from "../../cards/cosmetics.ts";
import { FullArtOwned, OwnCopy, useFullArt, useOwnCopy } from "../../cards/fullArt.ts";
import { readerName, readerTerms } from "../../cards/chinese.ts";
import { costText } from "../../patches/diff.ts";
import { NEW_RIBBON_SET } from "../../patches/ribbon.ts";
import { t, useLocale } from "../../i18n/i18n.ts";
import { winRateText } from "../../stats/TierChip.tsx";
import type { CardWinRateInfo } from "./filters.ts";
import { mountedAt, poolCell, poolRowTracks } from "./poolWindow.ts";
import { CARD_POOL, addPoolId, poolCardId, poolRateId } from "./testids.ts";
import { usePoolWindow } from "./usePoolWindow.ts";
import type { Holder } from "./workshop.ts";

/**
 * How many of the pool's cards a grid's first render draws (#2266): more than any screen shows at
 * once. The rest follow in a render that yields to the pointer and the keyboard.
 */
export const POOL_FIRST_CARDS = 48;

/** Where a pool card already is: in the open deck, in a compared deck, or nowhere that matters. */
export type PoolPlace = "deck" | Holder | null;

/** R1956000: the cards that are the viewer's own copies, and the cosmetics they own on them. */
export type OwnCopies = { cards: ReadonlySet<string>; owned: CardOwnership };

/**
 * R1956000: `children` drawn as the viewer's own copy of `cardId`, owning what `own.owned` holds, when `own`
 * names the card. It always renders both providers, so a face below keeps its place when `own` arrives.
 */
export function AsOwnCopy({
  own,
  cardId,
  children,
}: {
  own: OwnCopies | undefined;
  cardId: string;
  children?: ReactNode;
}): ReactElement {
  const outer = useContext(OwnershipContext);
  const mine = own !== undefined && own.cards.has(cardId);
  return (
    <FullArtOwned owned={mine ? own.owned : outer}>
      <OwnCopy own={mine}>{children}</OwnCopy>
    </FullArtOwned>
  );
}

type PoolGridBaseProps = {
  /** The visible pool, already filtered and sorted (`visiblePool`, or the almanac's `almanacPool`). */
  ids: readonly string[];
  catalog: CatalogSnapshot;
  onInspect: (cardId: string) => void;
  /** R1383: the set whose cards wear the "New" ribbon; `NEW_RIBBON_SET` when absent, null for none. */
  ribbon?: SetName | null;
  /** R1956000: the cards drawn as the viewer's own copies (the signed-in Almanac's); none when absent. */
  own?: OwnCopies;
  /** #2334: mount only the rows of cards near the view (the Almanac's), not the whole pool. */
  virtual?: boolean;
  /** R6124000: the rates the pool is sorted by; each card wears its rate. Absent while the sort is not Win % or its rates are not in. */
  winRates?: ReadonlyMap<string, CardWinRateInfo>;
};

/** The deck editor's half: the open deck, ownership and the "+". */
export type PoolGridDeckProps = {
  /** The open deck's name, for the "+" label. */
  deckName: string;
  /** Null when the collection could not be read: then nothing claims to be owned or unowned. */
  collection: Collection | null;
  inDeck: ReadonlySet<string>;
  /** Card id → the compared deck that holds it (R251). */
  holders: ReadonlyMap<string, Holder>;
  refusedCardId: string | null;
  onAdd: (cardId: string) => void;
};

/** A read-only grid passes none of the deck editor's props. */
type NoDeckProps = { [Key in keyof PoolGridDeckProps]?: undefined };

export type PoolGridProps = PoolGridBaseProps & (PoolGridDeckProps | NoDeckProps);

/** One card's share of the deck editor's props; null in a read-only grid. */
type PoolItemDeck = {
  deckName: string;
  place: PoolPlace;
  /** True or false when the collection is known, null when it is not. */
  owned: boolean | null;
  refused: boolean;
  onAdd: (cardId: string) => void;
};

type PoolItemProps = {
  cardId: string;
  def: CardDef;
  deck: PoolItemDeck | null;
  /** R1383: the card wears the "New" ribbon. */
  fresh: boolean;
  /** #2334: the grid area a virtual grid places the card in; it then takes no part in the grid's flow. */
  area?: string | undefined;
  /** R6124000: the card's figures in the rates the pool is sorted by; none for a card the server holds none for. */
  rate?: CardWinRateInfo | undefined;
  /** R6124000: the grid is in rate mode, so the card wears a badge even with no figures. */
  rated: boolean;
  onInspect: (cardId: string) => void;
};

type PoolHandlers = Pick<PoolItemDeck, "onAdd"> & { onInspect: (cardId: string) => void };

/** The badge on a card that is already somewhere: "In deck", or "In <compared deck>". */
export function placeWords(place: PoolPlace): string | null {
  if (place === null) return null;
  return place === "deck" ? t("In deck") : t("In {name}", { name: place.name });
}

/**
 * The pool card's accessible name (R432). A token that prints a rarity (R503) is named by both, as
 * its face shows both (R1177001).
 */
export function poolCardLabel(
  def: CardDef,
  place: PoolPlace = null,
  owned: boolean | null = null,
  fresh = false,
): string {
  // The type and rarity in the card frame's own words (cards/chinese.ts, R1303).
  const terms = readerTerms();
  const rarity = terms?.rarities[def.rarity] ?? def.rarity;
  const printed = def.printedRarity;
  const rarityWords =
    printed === undefined ? rarity : t("{rarity}, printed {printed}", { rarity, printed: terms?.rarities[printed] ?? printed });
  const parts = [readerName(def), terms?.types[def.type] ?? def.type, t(costText(def.cost)), rarityWords];
  if (fresh) parts.push(t("new"));
  if (place === "deck") parts.push(t("in this deck"));
  else if (place !== null) parts.push(t("in {deck}, unavailable", { deck: place.name }));
  if (owned === false) parts.push(t("not in your collection"));
  return t("{card}. Show details", { card: parts.join(t(", ")) });
}

/** Whether the browser reports a `content-visibility: auto` holder nearing the screen. */
const SEES_NEAR =
  typeof HTMLElement !== "undefined" && "oncontentvisibilityautostatechange" in HTMLElement.prototype;

/**
 * A pool card's face, drawn the first time the browser un-skips its holder and kept after; a skipped face
 * holds nothing, since reading its style forces a layout of the whole page. No event: every face at once.
 */
function PoolFace({ children }: { children: ReactNode }): ReactElement {
  const holder = useRef<HTMLSpanElement>(null);
  const [near, setNear] = useState(!SEES_NEAR);
  // Before the first frame, which is when the browser decides whether the holder is skipped.
  useLayoutEffect(() => {
    const element = holder.current;
    if (near || element === null) return undefined;
    const onState = (event: Event): void => {
      if ((event as Event & { skipped?: boolean }).skipped === false) setNear(true);
    };
    element.addEventListener("contentvisibilityautostatechange", onState);
    return () => {
      element.removeEventListener("contentvisibilityautostatechange", onState);
    };
  }, [near]);
  return (
    <span ref={holder} className="db-card-face" aria-hidden="true" data-skippable="">
      {near ? children : null}
    </span>
  );
}

/** R6124000: a card's win rate as the card detail reads it, or "not enough games". */
function PoolWinRate({ cardId, rate }: { cardId: string; rate: CardWinRateInfo | undefined }): ReactElement {
  const text = rate !== undefined && rate.hasEnoughGames && rate.winRate !== null ? winRateText(rate.winRate) : null;
  return (
    <span
      className="db-rate"
      data-testid={poolRateId(cardId)}
      data-enough={text === null ? "false" : "true"}
      aria-hidden="true"
    >
      {text ?? t("not enough games")}
    </span>
  );
}

function PoolItem({ cardId, def, deck, fresh, area, rate, rated, onInspect }: PoolItemProps): ReactElement {
  const locale = useLocale();
  const place = deck?.place ?? null;
  const badge = placeWords(place);

  const face = useMemo(() => faceModelIn({ defId: cardId, def, radiant: false }, locale), [cardId, def, locale]);
  // R1313000: a full art the viewer does not own prints its words, and opens a preview as they do.
  const fullArtOn = useFullArt(cardId);
  // R3838001: below an `AlwaysFullText` (the Almanac) every card with words opens the preview, its text beside it.
  const alwaysText = useAlwaysFullText();
  // R1956000: the viewer's own copy wears their picks; a card the collection says is unowned is not one.
  const worn = useOwnCopy() && deck?.owned !== false;
  const isFs = useCanOpenFullScreen(face, cardId, worn);
  const inspect = useInspectTrigger(
    { key: poolCardId(cardId), face },
    {
      hover: showsFullText(face, undefined, fullArtOn, alwaysText),
      holdAnyPointer: isFs ? true : undefined,
      onLongPress: (pointerId, pointerType) => {
        if (isFs && pointerType !== "touch") {
          openFullScreenArt({
            defId: cardId,
            radiant: face.radiant,
            name: face.name,
            heldPointerId: pointerId,
          });
          return;
        }
        onInspect(cardId);
      },
      onContextMenu: () => {
        onInspect(cardId);
      },
    },
  );

  return (
    <div
      className={area === undefined ? "db-item" : "db-item db-item--placed"}
      data-card={cardId}
      style={area === undefined ? undefined : { gridArea: area }}
    >
      <button
        type="button"
        className="db-card"
        data-testid={poolCardId(cardId)}
        data-card={cardId}
        // `e2e/support/testids.ts` exports this as ILLEGAL: a card the builder will not put in the
        // open deck, because it is there already or a compared deck holds it.
        data-legal={deck === null ? undefined : place === null ? "true" : "false"}
        data-in-deck={place === "deck" ? "true" : undefined}
        data-unavailable={place !== null && place !== "deck" ? "true" : undefined}
        data-held-by={place !== null && place !== "deck" ? place.name : undefined}
        data-refused={deck?.refused === true ? "true" : undefined}
        data-owned={deck === null || deck.owned === null ? undefined : deck.owned ? "true" : "false"}
        data-rarity={def.rarity}
        aria-disabled={deck === null ? undefined : place !== null}
        aria-label={poolCardLabel(def, place, deck?.owned ?? null, fresh)}
        onClick={() => {
          onInspect(cardId);
        }}
        {...inspect.handlers}
      >
        {/* `data-skippable` (fit.ts SKIPPABLE_ATTRIBUTE): deckbuilder.css lets the browser skip the
            face's layout off screen, and the face is drawn and fitted when it is near (#263). */}
        {/* R2098000: its terms show their rule on hover and long press; they take no focus inside this button, whose face is aria-hidden. */}
        <PoolFace>
          <TermTips>
            <CardFace face={face} layout="full" lazyArt worn={worn} />
          </TermTips>
        </PoolFace>
        {fresh ? (
          <span className="db-new" data-new-set={def.set} aria-hidden="true">
            {t("New")}
          </span>
        ) : null}
        {badge === null ? null : (
          <span className="db-held" data-place={place === "deck" ? "deck" : "other"} aria-hidden="true">
            {badge}
          </span>
        )}
        {rated ? <PoolWinRate cardId={cardId} rate={rate} /> : null}
      </button>
      {deck === null ? null : (
        <button
          type="button"
          className="db-add"
          data-testid={addPoolId(cardId)}
          // Already placed: the same refusal a drag gets, so it still reports why, but says it is off.
          aria-disabled={place !== null}
          aria-label={t("Add {card} to {deck}", { card: readerName(def), deck: deck.deckName })}
          title={t("Add to {deck}", { deck: deck.deckName })}
          onClick={() => {
            deck.onAdd(cardId);
          }}
        >
          <span aria-hidden="true">+</span>
        </button>
      )}
      {inspect.overlay}
    </div>
  );
}

/**
 * Whether a pool card would draw the same: `itemDeck` builds its deck share anew on each render, so
 * that is compared field by field (#2266).
 */
function samePoolItem(before: PoolItemProps, after: PoolItemProps): boolean {
  if (
    before.cardId !== after.cardId ||
    before.def !== after.def ||
    before.fresh !== after.fresh ||
    before.area !== after.area ||
    before.rated !== after.rated ||
    before.rate !== after.rate ||
    before.onInspect !== after.onInspect
  ) {
    return false;
  }
  const was = before.deck;
  const is = after.deck;
  if (was === null || is === null) return was === is;
  return (
    was.deckName === is.deckName &&
    was.place === is.place &&
    was.owned === is.owned &&
    was.refused === is.refused &&
    was.onAdd === is.onAdd
  );
}

/** A filter, sort, ownership or deck change re-renders only the cards it changes (#2266). */
const PoolCard = memo(PoolItem, samePoolItem);

function itemDeck(props: PoolGridProps, cardId: string, handlers: PoolHandlers): PoolItemDeck | null {
  if (props.onAdd === undefined) return null;
  const { deckName, collection, inDeck, holders, refusedCardId } = props;
  return {
    deckName,
    place: inDeck.has(cardId) ? "deck" : (holders.get(cardId) ?? null),
    owned: collection === null ? null : (collection[cardId] ?? 0) > 0,
    refused: refusedCardId === cardId,
    onAdd: handlers.onAdd,
  };
}

/**
 * The screen's handlers change more often than its cards do (DeckEditor's `add` with every card the
 * deck takes), so the cards get these, which never change and call the latest.
 */
function usePoolHandlers(props: PoolGridProps): PoolHandlers {
  const latest = useRef(props);
  useLayoutEffect(() => {
    latest.current = props;
  });
  return useMemo<PoolHandlers>(
    () => ({
      onInspect: (cardId) => {
        latest.current.onInspect(cardId);
      },
      onAdd: (cardId) => {
        latest.current.onAdd?.(cardId);
      },
    }),
    [],
  );
}

/** One card of the pool: null for an id the catalog does not hold. */
function poolCard(props: PoolGridProps, handlers: PoolHandlers, cardId: string, area?: string): ReactElement | null {
  const { catalog, ribbon = NEW_RIBBON_SET, own, winRates } = props;
  const def = catalog.cards[cardId];
  if (def === undefined) return null;
  return (
    <AsOwnCopy key={cardId} own={own} cardId={cardId}>
      <PoolCard
        cardId={cardId}
        def={def}
        deck={itemDeck(props, cardId, handlers)}
        fresh={ribbon !== null && def.set === ribbon}
        area={area}
        rated={winRates !== undefined}
        rate={winRates?.get(cardId)}
        onInspect={handlers.onInspect}
      />
    </AsOwnCopy>
  );
}

export default function PoolGrid(props: PoolGridProps): ReactElement {
  return props.virtual === true ? <WindowedPool {...props} /> : <StagedPool {...props} />;
}

/** Every card, the first POOL_FIRST_CARDS of them first (#2266). */
function StagedPool(props: PoolGridProps): ReactElement {
  const { ids } = props;
  const handlers = usePoolHandlers(props);
  // A pool that grows draws only as many of its own cards as the last render drew, until the
  // background render has drawn the rest, so the grid never shows a card the pool no longer holds;
  // one that shrinks or reorders is drawn at once.
  const deferred = useDeferredValue(ids, ids.slice(0, POOL_FIRST_CARDS));
  const shown = ids.length > deferred.length ? ids.slice(0, deferred.length) : ids;

  return (
    <section className="db-pool" aria-label={t("Card pool")} data-testid={CARD_POOL}>
      {shown.map((cardId) => poolCard(props, handlers, cardId))}
    </section>
  );
}

/** Only the rows near the view (#2334); the grid's row tracks hold the place of the rest. */
function WindowedPool(props: PoolGridProps): ReactElement {
  const { ids } = props;
  const handlers = usePoolHandlers(props);
  const section = useRef<HTMLElement>(null);
  const view = usePoolWindow(section, ids.length);
  // The card that has focus stays mounted where the pool scrolls away from it (a page down on the
  // keyboard), or the focus would fall to the page.
  const [held, setHeld] = useState<string | null>(null);

  const rows = view === null || view === "all" ? null : view;
  const mounted = mountedAt(view, ids.length, held === null ? -1 : ids.indexOf(held), POOL_FIRST_CARDS);

  return (
    <section
      ref={section}
      className={rows === null ? "db-pool" : "db-pool db-pool--virtual"}
      aria-label={t("Card pool")}
      data-testid={CARD_POOL}
      style={rows === null ? undefined : { gridTemplateRows: poolRowTracks(ids.length, rows) }}
      onFocus={(event) => {
        const item = event.target instanceof Element ? event.target.closest<HTMLElement>(".db-item") : null;
        setHeld(item?.dataset.card ?? null);
      }}
      onBlur={(event) => {
        // Focus moving to another card of the pool is the next card's focus to say.
        if (!(event.relatedTarget instanceof Node && event.currentTarget.contains(event.relatedTarget))) setHeld(null);
      }}
    >
      {mounted.map((at) => {
        const cardId = ids[at];
        if (cardId === undefined) return null;
        return poolCard(
          props,
          handlers,
          cardId,
          rows === null ? undefined : poolCell(at, rows.columns),
        );
      })}
    </section>
  );
}
