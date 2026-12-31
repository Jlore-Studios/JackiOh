// Where a damage's source is drawn, for the rows that fly from it (cues.ts) and for the cause-to-target
// link every damage splat carries (Issue #9800), the motifs' included, and the plate naming a board wipe's
// cause (R10110000). It reads the redacted view and the planner's memory only (R202), and lives here because
// cues.ts imports the motifs.

import type { PlayerView } from "@jackioh/shared";

import { readerNameOf } from "../cards/chinese.ts";
import { HIDDEN_ID } from "../game/animations.ts";
import { sideOf, testid, type Side } from "../game/contract.ts";
import { CATALOG } from "../wire/cards.ts";
import { tid } from "./build.ts";
import { FX_CAUSE_TAG_TAIL_MS } from "./constants.ts";
import type { FxAnchor, FxCauseTagCue, FxMemory, FxSplatLink } from "./types.ts";
import { unitsShown } from "../game/twoMan.ts";

const SIDES: readonly Side[] = ["you", "opponent"];

type FxSourceKind = "unit" | "backrow" | "hand" | "trap" | "hero";

/** Where `id` is rendered in `view` and as what, mirroring `locateInstance`'s search order. */
function renderedSource(view: PlayerView, id: string): { anchor: FxAnchor; kind: FxSourceKind } | null {
  for (const side of SIDES) {
    const sv = side === "you" ? view.you : view.opponent;
    for (const unit of unitsShown(sv)) {
      if (unit !== null && unit.instanceId === id) return { anchor: tid(testid.card(id)), kind: "unit" };
    }
    for (const slot of sv.backrow) {
      if (slot !== null && slot.faceDown === false && slot.instanceId === id) {
        return { anchor: tid(testid.card(id)), kind: "backrow" };
      }
    }
  }
  const hand = view.you.hand;
  if (Array.isArray(hand) && hand.some((card) => card.instanceId === id)) {
    return { anchor: tid(testid.handCard(id)), kind: "hand" };
  }
  return null;
}

/** Where a non-combat damage source is drawn, or null. */
export function sourceAnchor(
  sourceId: string | null,
  view: PlayerView,
  memory: FxMemory,
): { anchor: FxAnchor; kind: FxSourceKind } | null {
  if (sourceId === null || sourceId === HIDDEN_ID) return null;
  const rendered = renderedSource(view, sourceId);
  if (rendered !== null) return rendered;
  const zone = memory.trapZoneOf(sourceId);
  if (zone !== undefined) {
    return { anchor: tid(testid.zone(sideOf(view, zone.player), zone.row, zone.lane)), kind: "trap" };
  }
  const caster = memory.casterOf(sourceId);
  if (caster !== undefined) return { anchor: tid(testid.hero(sideOf(view, caster))), kind: "hero" };
  return null;
}

/** A cause as a link names it: where it is drawn and, for one drawn only as its caster's hero, its own instance (`play`). */
export type FxCause = { anchor: FxAnchor | null; play?: string };

export function causeOf(sourceId: string | null, view: PlayerView, memory: FxMemory): FxCause {
  const src = sourceAnchor(sourceId, view, memory);
  if (src === null || sourceId === null) return { anchor: null };
  return src.kind === "hero" ? { anchor: src.anchor, play: sourceId } : { anchor: src.anchor };
}

/**
 * Issue #9800: the cause-to-target edge from `cause` to `to`, or undefined when either end is no testid.
 * Issue #10110: `play` rides along (`causeOf`), for the showcase that names that very play.
 */
export function linkOf(cause: FxAnchor | null, to: FxAnchor, play?: string): FxSplatLink | undefined {
  if (cause === null || cause.kind !== "testid" || to.kind !== "testid") return undefined;
  return { from: cause.testid, to: to.testid, ...(play === undefined ? {} : { play }) };
}

/**
 * R10110000: the plate naming the cause of a board wipe on one card it takes (`card`, a testid), or null
 * for a card the seat cannot read or does not know (R202). The name is the one the reader reads. Its link
 * starts where the cause is drawn, else at `fallback`, when its card has left every place the view draws.
 */
export function causeTagCue(
  cause: { defId: string; sourceId: string; fallback: string },
  card: string,
  view: PlayerView,
  memory: FxMemory,
  durationMs: number,
): FxCauseTagCue | null {
  const def = cause.defId === HIDDEN_ID ? undefined : (CATALOG[cause.defId] ?? view.defs?.[cause.defId]);
  if (def === undefined) return null;
  const { anchor, play } = causeOf(cause.sourceId, view, memory);
  const at = tid(card);
  const link = linkOf(anchor, at, play) ?? { from: cause.fallback, to: card };
  return {
    kind: "causeTag",
    text: readerNameOf(cause.defId, def.name, def),
    at,
    link,
    delayMs: 0,
    durationMs: durationMs + FX_CAUSE_TAG_TAIL_MS,
  };
}
