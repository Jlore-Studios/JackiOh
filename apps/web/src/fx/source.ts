// Where a damage's source is drawn, for the rows that fly from it (cues.ts) and for the cause-to-target
// link every damage splat carries (Issue #9800), the motifs' included. It reads the redacted view and the
// planner's memory only (R202), and lives here because cues.ts imports the motifs.

import type { PlayerView } from "@jackioh/shared";

import { HIDDEN_ID } from "../game/animations.ts";
import { sideOf, testid, type Side } from "../game/contract.ts";
import { tid } from "./build.ts";
import type { FxAnchor, FxMemory } from "./types.ts";

const SIDES: readonly Side[] = ["you", "opponent"];

type FxSourceKind = "unit" | "backrow" | "hand" | "trap" | "hero";

/** Where `id` is rendered in `view` and as what, mirroring `locateInstance`'s search order. */
function renderedSource(view: PlayerView, id: string): { anchor: FxAnchor; kind: FxSourceKind } | null {
  for (const side of SIDES) {
    const sv = side === "you" ? view.you : view.opponent;
    for (const unit of sv.units) {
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
