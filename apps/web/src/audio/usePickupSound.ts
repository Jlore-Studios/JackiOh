// R655: a Unit's `attack` hook as the viewer picks it up to attack (drag lift or attacker click, only for a
// legal attacker). A client cue, nothing sent (rule 7); reads only the viewer's own units (R203). Never throws.
// Plays through the board's scope (R5633000), so it cuts when the board leaves; a silent board (R2095000) plays nothing.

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
