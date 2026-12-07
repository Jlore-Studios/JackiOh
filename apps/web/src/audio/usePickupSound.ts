// R655: a Unit's `attack` hook, played as the viewer picks it up to attack, as in Hearthstone: `Game`
// calls it on a drag's lift (`DragLayer`'s `onLift`) and on a click choosing the attacker, both only for a
// Unit `legalActions` lets attack (`planDrag`, `onClickTarget`). Nothing plays on the drop, a cancel or
// the hit, and nothing is sent: a client cue, not a game event (CLAUDE.md rule 7). It reads only the
// viewer's own units in the view the board shows (R203). It never throws. It plays through the board's
// scope (R5633000), so it cuts when the board leaves; a silent board (R2095000) has none and plays nothing.

import { useCallback, useLayoutEffect, useRef } from "react";

import type { PlayerView } from "@jackioh/shared";

import type { AudioScope } from "./types.ts";

export function usePickupSound(view: PlayerView, scope: AudioScope | null): (attackerId: string) => void {
  const viewRef = useRef(view);
  useLayoutEffect(() => {
    viewRef.current = view;
  }, [view]);
  return useCallback(
    (attackerId: string) => {
      if (scope === null) return;
      try {
        const unit = viewRef.current.you.units.find((u) => u !== null && u.instanceId === attackerId);
        if (unit != null) scope.playPickup(unit.defId);
      } catch {
        // Sound is never a rule: a failure drops the cue and keeps the drag.
      }
    },
    [scope],
  );
}
