// R655: a Unit's `attack` hook as the viewer picks it up to attack (drag lift or attacker click, only for a
// legal attacker). A client cue, nothing sent (rule 7); reads only the viewer's own units (R203). Never throws.

import { useCallback, useRef } from "react";

import type { PlayerView } from "@jackioh/shared";

import { getAudioEngine } from "./engine.ts";

export function usePickupSound(view: PlayerView): (attackerId: string) => void {
  const viewRef = useRef(view);
  viewRef.current = view;
  return useCallback((attackerId: string) => {
    try {
      const unit = viewRef.current.you.units.find((u) => u !== null && u.instanceId === attackerId);
      if (unit != null) getAudioEngine().playPickup(unit.defId);
    } catch {
      // Sound is never a rule: a failure drops the cue and keeps the drag.
    }
  }, []);
}
