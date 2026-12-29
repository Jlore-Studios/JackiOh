// R10183000: which played Units charge before they fly. A Unit played from the hand swells and
// lights up for UNIT_CHARGE_MS (damageFeel.ts) while its picture comes out of the frame, then flies
// the flight it always flew, landing the landing its tier always landed. Presentation only
// (CLAUDE.md rule 7): it reads public events and the viewer's own view and changes no resolution,
// timing or legality beyond the queue's own extended entry.

import type { PlayerView } from "@jackioh/shared";

import { locateInstance, type AnimationEntry, type ChargeResolver } from "./animations.ts";
import type { CardLookup } from "./catalog.ts";
import { UNIT_SLAM } from "./damageFeel.ts";
import { sideOf } from "./contract.ts";
import { slamTierFor } from "./slamResolver.ts";

/**
 * R10183000: the tier a played Unit charges at, or null when its entry flies as it does today.
 * Only a collapsed `cardPlayed` + `summoned` pair into a unit zone, played from a hand, with no
 * entrance and no set piece of its own: never a lone summon, a cast (`entry.cast`), a cast on draw
 * or from the deck (`onDraw`, or the queue's `castOnDrawAt` over the batch), a play from a
 * graveyard (`from`, public), a backrow landing (a set moves like a set, R2111000), an entry with
 * an entrance or a set piece, a card with an entrance of its own (`hasEntrance`), or a tier whose
 * slam hangs already (`UNIT_SLAM[tier].anticipationMs`, Huge and MASSIVE: the tier, not the
 * entry's slam, which the burst budget may have spent).
 *
 * From a hand: on the viewer's own seat the card stands in the hand (`hand-card-…`) of the view
 * the entry was planned against (pre-batch: the only board that still has it); on the other seat,
 * whose hand is a count only (§10.8), no pile that view lists holds it. A Unit-row play the viewer
 * cannot read charges like any other: the row is public and the length is constant, so it says
 * nothing (R202, rule 7). The tier is read off the newest view, where the Unit stands as it landed,
 * as `slamTierFor` does.
 */
export function chargeTierFor(
  entry: AnimationEntry,
  newest: PlayerView,
  lookup: CardLookup | null,
  hasEntrance: (defId: string) => boolean,
): ReturnType<ChargeResolver> {
  const [played, next] = entry.events;
  if (entry.cast !== undefined || entry.entrance !== undefined || entry.setPiece !== undefined) return null;
  if (played === undefined || played.type !== "cardPlayed" || next === undefined || next.type !== "summoned") return null;
  if (next.instanceId !== played.instanceId || next.row !== "units") return null;
  if (played.from === "graveyard" || played.onDraw === true) return null;
  const mine = sideOf(entry.view, played.player) === "you";
  const at = locateInstance(entry.view, played.formerId ?? played.instanceId);
  if (mine ? at === null || !at.startsWith("hand-card-") : at !== null) return null;
  const tier = slamTierFor(next, newest, lookup);
  if (UNIT_SLAM[tier].anticipationMs > 0) return null;
  if (hasEntrance(played.defId)) return null;
  return tier;
}

/**
 * R10183000: the queue's charge resolver, reading the newest view and the catalog at each enqueue.
 * The hand check reads the entry's own planned-against view (pre-batch); the tier reads `view`.
 */
export function createChargeResolver(
  view: () => PlayerView,
  lookup: () => CardLookup | null,
  hasEntrance: (defId: string) => boolean,
): ChargeResolver {
  return (entry) => chargeTierFor(entry, view(), lookup(), hasEntrance);
}
