// `CardView` omits names, types, tags and text (SPEC §10.8; BUILD M5-T1); the public catalog (§5.1,
// §9.4 `catalogVersion`) is the client's fallback.
// Match-made cards (R77, R102, R179) and rolled Heroic Powers come from `PlayerView.defs` and
// `HeroView.powers` (R243), after the catalog in `useCardInfo`.

import { createContext, createElement, useContext, useMemo, type ReactElement, type ReactNode } from "react";

import {
  fillParams,
  type CardDef,
  type CardDefs,
  type CardType,
  type CardView,
  type PlayerView,
  type Rarity,
  type Tag,
  type UnitView,
} from "@jackioh/shared";

import { pastVersionOf, versionedName } from "../cards/fused.ts";
import { glitchInfo, isGlitch } from "../cards/glitch.ts";
import { useKept } from "./useKept.ts";
import type { RolledPower } from "../wire/generated/RolledPower.ts";
import type { FaceModel } from "../cards/model.ts";
import type { NamedTally } from "../cards/tallies.ts";

export type CardInfo = {
  name: string;
  type: CardType;
  /** §8 text for the face being shown. */
  text: string;
  tags: readonly Tag[];
  /** Spells have neither printed attack nor health. */
  attack?: number;
  health?: number;
  def?: CardDef;
  /** The catalog rarity (public, §5.1); the effects layer's Legendary and Mythic entrances read it. */
  rarity?: Rarity;
  /**
   * R9952002: set by a mode whose cards read otherwise than the card game's. `def` then goes by an id of the mode's own,
   * so the card's words are taken from it alone, and this has the last word on the face, `card` where one is in play.
   */
  finish?: (face: FaceModel, card?: CardView) => FaceModel;
  /** R10354004: what such a mode pins on `card` on its board. */
  badge?: (card: CardView) => ReactElement | null;
};

export type CardLookup = (defId: string, radiant: boolean) => CardInfo | undefined;

export const CatalogContext = createContext<CardLookup | null>(null);

const FROM_DEFS = new WeakMap<CardDefs, CardLookup>();

/**
 * The names and faces a defs object holds, built once per object: the same function on every call for
 * the same defs, never shared across two objects. It reads `defs` on each answer, so it cannot go stale.
 */
export function lookupFromDefs(defs: CardDefs): CardLookup {
  let lookup = FROM_DEFS.get(defs);
  if (lookup === undefined) {
    lookup = buildLookup(defs);
    FROM_DEFS.set(defs, lookup);
  }
  return lookup;
}

function buildLookup(defs: CardDefs): CardLookup {
  return (defId, radiant) => {
    const def = defs[defId];
    if (def === undefined) return undefined;
    return infoOfDef(defId, def, radiant);
  };
}

/**
 * R8688000: a definition the view hands over whole (`PendingOption.face`, a past version under its card's
 * id) read as a lookup reads one, so it is drawn with its own stats and text rather than the catalog's. R9534000: a
 * past version's name ends with its version: its id's, or `past` where the view hands it over under its card's id.
 */
export function infoOfDef(defId: string, def: CardDef, radiant: boolean, past: string | null = pastVersionOf(defId)): CardInfo {
  const face = radiant ? def.radiant : def.base;
  const info: CardInfo = {
    name: past === null ? def.name : versionedName(def.name, past),
    // B2.7: a face with its own type is that type (Classic+ #22's Radiant Field Trap).
    type: face.type ?? def.type,
    // B3.4: the face's `{key}` numbers filled in with its printed values; a raw placeholder never shows.
    text: fillParams(def, radiant ? "radiant" : "base"),
    tags: def.tags,
    attack: face.attack,
    health: face.health,
    def,
    rarity: def.rarity,
  };
  // Glitch's name and text are corrupted wherever a lookup answers for it (cards/glitch.ts).
  return isGlitch(defId) ? glitchInfo(info) : info;
}

/** `useCardInfo`, or the definition an option hands over whole (R8688000), which wins. */
export function useOptionCardInfo(defId: string, radiant: boolean, face: CardDef | undefined, past?: string): CardInfo {
  const info = useCardInfo(defId, radiant);
  return face === undefined ? info : infoOfDef(defId, face, radiant, past ?? null);
}

/** What to show when no catalog is loaded: the def id, never a guess at a name. */
export function unknownCard(defId: string): CardInfo {
  return { name: defId, type: "Unit", text: "", tags: [] };
}

export type MatchCards = {
  defs: CardDefs;
  powers: ReadonlyMap<string, RolledPower>;
};

const NO_MATCH_CARDS: MatchCards = { defs: {}, powers: new Map() };

export const MatchCardsContext = createContext<MatchCards>(NO_MATCH_CARDS);

export function matchCardsOf(view: PlayerView): MatchCards {
  const powers = new Map<string, RolledPower>();
  for (const seat of [view.you, view.opponent]) {
    for (const power of seat.hero.powers ?? []) powers.set(power.instanceId, { name: power.name });
  }
  return { defs: view.defs ?? {}, powers };
}

/** #3633: the same match-made definitions (one object, or none on either side) and the same rolled powers. */
export function sameMatchCards(a: MatchCards, b: MatchCards): boolean {
  if (a.defs !== b.defs && (Object.keys(a.defs).length > 0 || Object.keys(b.defs).length > 0)) return false;
  if (a.powers.size !== b.powers.size) return false;
  for (const [instanceId, power] of a.powers) if (b.powers.get(instanceId)?.name !== power.name) return false;
  return true;
}

export function MatchCardsProvider({ view, children }: { view: PlayerView; children?: ReactNode }): ReactElement {
  const fresh = useMemo(() => matchCardsOf(view), [view]);
  // #3633: a new view that makes and rolls nothing new keeps the value, so no card is drawn again for it.
  const value = useKept(fresh, sameMatchCards);
  return createElement(MatchCardsContext.Provider, { value }, children);
}

const WITH_DEFS = new WeakMap<CardLookup, WeakMap<CardDefs, CardLookup>>();

function hasDefs(defs: CardDefs): boolean {
  for (const _ in defs) return true;
  return false;
}

/**
 * A lookup that reads the catalog first and the match's own definitions next (R243). One function per
 * (catalog, defs) pair of objects, so a render that asks again gets the one it got before.
 */
export function withMatchDefs(lookup: CardLookup | null, defs: CardDefs | undefined): CardLookup | null {
  if (defs === undefined || !hasDefs(defs)) return lookup;
  const fromMatch = lookupFromDefs(defs);
  if (lookup === null) return fromMatch;
  let byDefs = WITH_DEFS.get(lookup);
  if (byDefs === undefined) {
    byDefs = new WeakMap();
    WITH_DEFS.set(lookup, byDefs);
  }
  let both = byDefs.get(defs);
  if (both === undefined) {
    both = (defId, radiant) => lookup(defId, radiant) ?? fromMatch(defId, radiant);
    byDefs.set(defs, both);
  }
  return both;
}

export function useCardInfo(defId: string, radiant: boolean): CardInfo {
  const lookup = useContext(CatalogContext);
  const match = useContext(MatchCardsContext);
  return withMatchDefs(lookup, match.defs)?.(defId, radiant) ?? unknownCard(defId);
}

/**
 * R2321000: the counts cards on the field keep on a Unit (`UnitView.tallies`), each with the name of
 * the card keeping it, read off the catalog as `useCardInfo` reads one. None for a card without.
 */
export function useTallies(unit: UnitView | null | undefined): readonly NamedTally[] {
  const lookup = useContext(CatalogContext);
  const match = useContext(MatchCardsContext);
  const tallies = unit?.tallies;
  if (tallies === undefined) return NO_TALLIES;
  const read = withMatchDefs(lookup, match.defs);
  return tallies.map((tally) => ({
    name: (read?.(tally.defId, false) ?? unknownCard(tally.defId)).name,
    value: tally.value,
    goal: tally.goal,
  }));
}

const NO_TALLIES: readonly NamedTally[] = [];

/** B5 E14: the definition of the Spell a copier has the text of (`CardView.copies`), when it copies one. */
export function useCopiedDef(card: CardView | null | undefined): CardDef | undefined {
  const copies = card?.copies;
  const info = useCardInfo(copies?.defId ?? "", copies?.radiant ?? false);
  return copies === undefined ? undefined : info.def;
}

export function useFieldPower(instanceId: string | undefined): RolledPower | undefined {
  const match = useContext(MatchCardsContext);
  return instanceId === undefined ? undefined : match.powers.get(instanceId);
}
