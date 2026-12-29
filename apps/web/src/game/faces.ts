// The face of a card in play: the one the board draws for a card the view lists, and the one the
// showcase, a log line, a pile and a prompt draw for a card the view names (SPEC §10.10).
//
// A face in play is the card as the view says it stands (R243). Everything is read off the view —
// never worked out — so none of it is a rule (CLAUDE.md rule 7). The collection's faces, the card as
// printed, are the deck builder's own (`faceModel` with no `inPlay`).
//
// The definition comes from the public catalog (§5.1), else from the match-made definitions the
// view carries (R243), else from nothing: the card is drawn by its id. The R97 sentinel names no
// card, so it has no face, and the callers draw a back.

import { useMemo } from "react";

import type { CardDef, CardType, CardView, PlayerView } from "@jackioh/shared";

// By path, not the barrel: cards/wheel/PileWheel.tsx builds its faces here.
import { faceModel, type FaceModel, type FaceSource, type RolledPower } from "../cards/model.ts";
import type { NamedTally } from "../cards/tallies.ts";
import { getLocale, useLocale, type Locale } from "../i18n/i18n.ts";
import { face } from "../wasm/index.ts";
import { lookupFromDefs, matchCardsOf, unknownCard, type CardInfo, type CardLookup } from "./catalog.ts";
import { useKept } from "./useKept.ts";

/** R97: the id and definition an event or a prompt carries in place of a card the viewer may not read. */
export const HIDDEN_CARD = "hidden";

/** The catalog's card, else the match's definition from the view, else an unknown card drawn by its id. */
export function infoFor(lookup: CardLookup | null, view: PlayerView, defId: string, radiant: boolean): CardInfo {
  const fromCatalog = lookup?.(defId, radiant);
  if (fromCatalog !== undefined) return fromCatalog;
  const defs = view.defs;
  const fromView = defs !== undefined && defs[defId] !== undefined ? lookupFromDefs(defs)(defId, radiant) : undefined;
  return fromView ?? unknownCard(defId);
}

/** What the view lists about a card beyond its printed face, and the face it makes (R243). */
export type LiveFacts = {
  /** A face-up backrow card's type, straight off `BackrowView`. */
  type?: CardType;
  /** The power a Heroic Power on the field rolled (`HeroView.powers`); a hand card carries its own. */
  fieldPower?: RolledPower;
  /** B5 E14: the definition of the Spell a copier's `copies` names. */
  copied?: CardDef;
  /** R2321000: the counts cards on the field keep on a unit, by their keepers' names (`useTallies`). */
  tallies?: readonly NamedTally[];
  /** #2437: the card lies in a hand, so its face carries its Temporary count. */
  inHand?: boolean;
};

/**
 * The face in play of a card the view lists: its live cost, and whatever else the view says about it. The
 * face model reads the card's account off the view (jackioh-shared `face/live.rs`); this passes the card, its
 * definition and the facts the view puts elsewhere.
 */
export function liveFace(info: CardInfo, card: CardView, facts: LiveFacts = {}, locale: Locale = getLocale()): FaceModel {
  const answer = face({
    call: "live",
    card: { ...card, defId: idFor(info, card.defId) },
    ...(info.def === undefined ? {} : { def: info.def }),
    name: info.name,
    facts: { ...facts, tallies: facts.tallies === undefined ? undefined : [...facts.tallies] },
    locale,
  });
  if (answer.answer !== "face") throw new Error(`the face model answered ${answer.answer} for a card`);
  return info.finish?.(answer.face) ?? answer.face;
}

/** The id the face model reads a card's words by: its own, or the one a mode gave its definition (R9952002). */
function idFor(info: CardInfo, defId: string): string {
  return info.finish === undefined ? defId : (info.def?.id ?? defId);
}

/** `faceModel` in the reader's language `locale`, for a memo that lists the locale it draws in (R711000). */
export function faceModelIn(source: FaceSource, locale: Locale): FaceModel {
  const answer = face({ call: "card", source, locale });
  if (answer.answer !== "face") throw new Error(`the face model answered ${answer.answer} for a card`);
  return answer.face;
}

/**
 * #4511: `faceModel` for a printed card memoized on exactly the inputs it takes, as `useLiveFace`
 * does for a card in play: a `FaceSource` is a fresh object per render, so the memo keys on its
 * stable contents (`def` from the module catalog, scalar fields, the small `live`/`inPlay` objects
 * by value, `tags` by value) and the reader's language (R711000), never on `def` by value. A hover,
 * scroll or keystroke re-render reuses the same face object, so `memo(CardFace)` skips; a language
 * switch rebuilds every face.
 */
export function useFaceModel(source: FaceSource): FaceModel {
  const { defId, def, name, type, radiant, liveCost, liveEmbiggenCost, fixedX, chinese } = source;
  // A language change recomputes the face, as CardFace's labels redraw.
  const locale = useLocale();
  // `source`, its `tags` array and its `live`/`inPlay` objects are fresh per render; each keeps one
  // identity while its contents do not change, so an unchanged card never crosses again.
  const tags = useKept(source.tags, sameTags);
  const live = useKept(source.live, sameJson);
  const inPlay = useKept(source.inPlay, sameJson);
  return useMemo(
    () => faceModelIn({ defId, def, name, type, radiant, liveCost, liveEmbiggenCost, fixedX, live, inPlay, chinese, tags }, locale),
    [def, defId, name, type, radiant, liveCost, liveEmbiggenCost, fixedX, live, inPlay, chinese, tags, locale],
  );
}

/**
 * #3478: `liveFace` memoized on exactly the inputs it takes: the card's view object (stable while
 * the view is), its definition (`info` itself is a fresh object per render, so the memo keys on
 * `info.def`/`info.name`, never `info`), the live facts (`tallies` is a fresh array per render, so
 * the memo keys on its contents, never the array) and the reader's language (R711000). A hover
 * re-render performs zero new crossings; a new view recomputes only the changed card's face; a
 * language switch recomputes every face. `card: null` draws the back's placeholder, as `Card.tsx`
 * does for a back (no identity to cross for).
 */
export function useLiveFace(info: CardInfo, card: CardView | null, facts: LiveFacts = {}): FaceModel {
  const { type, fieldPower, copied, inHand } = facts;
  // A language change recomputes the face, as CardFace's labels redraw.
  const locale = useLocale();
  // `info` and the `tallies` array are fresh per render; each keeps one identity while what the face
  // reads of it (`def`/`name`, the counts) does not change, so an unchanged card never crosses again.
  const kept = useKept(info, sameFaceInfo);
  const tallies = useKept(facts.tallies, sameTallies);
  return useMemo(
    () =>
      card === null
        ? faceModel({ defId: "", radiant: false })
        : liveFace(
            kept,
            card,
            {
              ...(type === undefined ? {} : { type }),
              ...(fieldPower === undefined ? {} : { fieldPower }),
              ...(copied === undefined ? {} : { copied }),
              ...(tallies === undefined || tallies.length === 0 ? {} : { tallies }),
              ...(inHand === undefined ? {} : { inHand }),
            },
            locale,
          ),
    [kept, card, type, fieldPower, copied, tallies, inHand, locale],
  );
}

/** What `liveFace` reads of a card's info: its definition and its name. */
export function sameFaceInfo(kept: CardInfo, next: CardInfo): boolean {
  return kept.def === next.def && kept.name === next.name;
}

function sameTags(kept: readonly string[] | undefined, next: readonly string[] | undefined): boolean {
  return (kept ?? []).join("\n") === (next ?? []).join("\n");
}

function sameJson(kept: unknown, next: unknown): boolean {
  return JSON.stringify(kept ?? null) === JSON.stringify(next ?? null);
}

function sameTallies(kept: readonly NamedTally[] | undefined, next: readonly NamedTally[] | undefined): boolean {
  const key = (tallies: readonly NamedTally[] | undefined): string =>
    (tallies ?? []).map((entry) => `${entry.name}\0${entry.value}\0${entry.goal}`).join("\n");
  return key(kept) === key(next);
}

function backrowType(card: CardView): CardType | undefined {
  return "faceDown" in card && card.faceDown === false && "type" in card ? (card.type as CardType) : undefined;
}

/**
 * Whether a card of this `defId` has a face: `listedFace` and `namedFace` give null for exactly the
 * others (the sentinel, or no id). #5136: a pile asks it to know it holds something to show without
 * building any face.
 */
export function hasFace(defId: string): boolean {
  return defId !== HIDDEN_CARD && defId !== "";
}

export function listedFace(
  lookup: CardLookup | null,
  view: PlayerView,
  card: CardView,
  /** The reader's language (R711000); the ambient one when the caller leaves it out, as `faceModel` reads it. */
  locale: Locale = getLocale(),
): FaceModel | null {
  if (!hasFace(card.defId)) return null;
  const info = infoFor(lookup, view, card.defId, card.radiant);
  const type = backrowType(card);
  const fieldPower = matchCardsOf(view).powers.get(card.instanceId);
  const copied = copiedDefOf(lookup, view, card);
  return liveFace(
    info,
    card,
    {
      ...(type === undefined ? {} : { type }),
      ...(fieldPower === undefined ? {} : { fieldPower }),
      ...(copied === undefined ? {} : { copied }),
    },
    locale,
  );
}

function copiedDefOf(lookup: CardLookup | null, view: PlayerView, card: CardView): CardDef | undefined {
  const copies = card.copies;
  return copies === undefined ? undefined : infoFor(lookup, view, copies.defId, copies.radiant).def;
}

export type NamedCard = {
  defId: string;
  radiant: boolean;
  /** The instance, so a card the view still lists is drawn as it stands. */
  instanceId?: string;
  /** A cost to show when the view lists the card nowhere (a play's `costPaid`). */
  cost?: number;
};

/**
 * The face in play of a card an event names, or null for the sentinel. A card the view still lists is
 * drawn as it stands there (`listedFace`); one it no longer lists is its definition as the game shows it,
 * at `cost` when one is given.
 */
export function namedFace(
  lookup: CardLookup | null,
  view: PlayerView,
  named: NamedCard,
  /** The reader's language (R711000); the ambient one when the caller leaves it out, as `faceModel` reads it. */
  locale: Locale = getLocale(),
): FaceModel | null {
  if (!hasFace(named.defId)) return null;
  const listed = named.instanceId === undefined ? null : cardInView(view, named.instanceId);
  if (listed !== null && listed.defId === named.defId) return listedFace(lookup, view, listed, locale);
  const info = infoFor(lookup, view, named.defId, named.radiant);
  const model = faceModel(
    {
      defId: idFor(info, named.defId),
      def: info.def,
      name: info.name,
      type: info.type,
      radiant: named.radiant,
      ...(named.cost === undefined ? {} : { liveCost: named.cost }),
      inPlay: {},
    },
    locale,
  );
  return info.finish?.(model) ?? model;
}

/**
 * The `CardView` for an instance anywhere the view shows cards face up. Null when the view shows it
 * nowhere, which is also what a hidden card gives.
 */
export function cardInView(view: PlayerView, instanceId: string): CardView | null {
  if (instanceId === HIDDEN_CARD) return null;
  for (const seat of [view.you, view.opponent]) {
    for (const unit of seat.units) {
      if (unit !== null && unit.instanceId === instanceId) return unit;
    }
    for (const entry of seat.backrow) {
      if (entry !== null && !entry.faceDown && entry.instanceId === instanceId) return entry;
    }
    for (const card of [...seat.graveyard, ...seat.exile, ...(seat.resolving ?? [])]) {
      if (card.instanceId === instanceId) return card;
    }
    if (Array.isArray(seat.hand)) {
      for (const card of seat.hand) {
        if (card.instanceId === instanceId) return card;
      }
    }
    // R7599000: a card seen in a hand that is a count.
    for (const shown of seat.revealedHand ?? []) {
      if (shown.card.instanceId === instanceId) return shown.card;
    }
  }
  return null;
}
