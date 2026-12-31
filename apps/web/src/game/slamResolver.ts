// #185: which tier a landing Unit slams at, for the animation queue (animations.ts `slamOf`), and
// R2722001: a readable card's type and rarity, for its entrance (`entranceOf`).
// A landing animates over the board as it stood before the Unit arrived (BUILD M5-T4), so its
// numbers come from the newest view, where the Unit stands as it landed (R97: only what the
// viewer's view shows). A Unit that has already left the field by the end of the burst is read off
// its printed face instead. Nothing here reads a card the view hides: the queue never asks about a
// landing behind the sentinel (`landingOf`).

import type { PlayerView, UnitView } from "@jackioh/shared";

import { HIDDEN_ID, type EntranceResolver, type LandedResolver, type LandingEvent, type SlamResolver } from "./animations.ts";
import type { CardLookup } from "./catalog.ts";
import { printedTributes, slamStatsOf, slamTier, type SlamTier } from "./unitSlam.ts";
import { unitsShown } from "./twoMan.ts";

/** The Unit with this instance id on either side's field, top of its pile or behind it in a pair (R10343025), in `view`. */
export function unitIn(view: PlayerView, instanceId: string): UnitView | null {
  for (const side of [view.you, view.opponent]) {
    for (const unit of unitsShown(side)) if (unit !== null && unit.instanceId === instanceId) return unit;
  }
  return null;
}

export function slamTierFor(event: LandingEvent, view: PlayerView, lookup: CardLookup | null): SlamTier {
  const unit = unitIn(view, event.instanceId);
  const info = lookup?.(event.defId, unit?.radiant ?? false);
  if (unit !== null) return slamTier(slamStatsOf(unit, info?.text));
  return slamTier({ attack: info?.attack ?? 0, health: info?.health ?? 0, armor: 0, indestructible: false, tributes: printedTributes(info?.text) });
}

/** The queue's resolver, reading the newest view and the catalog each time it is asked. */
export function createSlamResolver(view: () => PlayerView, lookup: () => CardLookup | null): SlamResolver {
  return (event) => slamTierFor(event, view(), lookup());
}

/**
 * Issue #8515: the stand-in Unit for a landing the queue animates while the board still shows the
 * pre-batch view. The Unit from the newest view when it survived there, else one built from the
 * catalog's printed face (CLAUDE.md rule 7: only what `view_for` and the events already show; an
 * opponent's hidden summon stays behind R97's sentinel because `landingOf` never names it and this
 * returns null for `HIDDEN_ID`).
 */
export function landedUnitOf(view: PlayerView, lookup: CardLookup | null, event: LandingEvent): UnitView | null {
  if (event.defId === HIDDEN_ID) return null;
  const found = unitIn(view, event.instanceId);
  if (found !== null) return found;
  const info = lookup?.(event.defId, false);
  if (info === undefined) return null;
  const attack = info.attack ?? 0;
  const health = info.health ?? 0;
  const cost = typeof info.def?.cost === "number" ? info.def.cost : 0;
  return {
    instanceId: event.instanceId,
    defId: event.defId,
    radiant: false,
    cost,
    owner: event.player,
    controller: event.player,
    attack,
    maxHealth: health,
    health,
    keywords: [],
    armor: 0,
    position: "ATK",
    counters: {},
    buried: 0,
    canAct: true,
  };
}

/** Issue #8515: the queue's stand-in resolver, reading the newest view and the catalog at each enqueue. */
export function createLandedResolver(view: () => PlayerView, lookup: () => CardLookup | null): LandedResolver {
  return (event) => landedUnitOf(view(), lookup(), event);
}

/**
 * R2722001: the queue's entrance resolver: a readable card's type and its rarity, a token's printed
 * one (B2.5), from the public catalog. The queue asks only about a card its seat's event names.
 */
export function createEntranceResolver(lookup: () => CardLookup | null): EntranceResolver {
  return (defId) => {
    const info = lookup()?.(defId, false);
    return info === undefined ? null : { type: info.type, rarity: info.def?.printedRarity ?? info.rarity };
  };
}
