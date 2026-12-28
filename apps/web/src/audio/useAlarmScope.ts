// R5633000: a clock alarm's own audio scope, for a clock whose beats belong to no board's scope.

import { useEffect, useRef } from "react";

import { getAudioEngine } from "./engine.ts";
import type { AudioScope } from "./types.ts";

/** It closes when its component leaves, cutting booked beats. */
export function useAlarmScope(): AudioScope {
  const scopeRef = useRef<AudioScope | null>(null);
  const scope = (scopeRef.current ??= getAudioEngine().scope());
  useEffect(() => {
    if (scopeRef.current === null) scopeRef.current = getAudioEngine().scope();
    return () => {
      scopeRef.current?.close();
      scopeRef.current = null;
    };
  }, []);
  return scope;
}
