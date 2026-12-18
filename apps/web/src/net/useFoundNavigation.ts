// One delayed match-found navigation (§9.4) for the three places that wait a beat so the
// "found" status paints, then go to the game: the queue follow (`liveGame.ts`), the challenge
// toast (`ChallengeToast.tsx`) and the play hub (`routes/play.tsx`). The hook owns only the
// timer; each call site keeps its own side effects and hands the hook only the decided target.

import { useEffect, useLayoutEffect, useRef } from "react";

import { MATCH_FOUND_NAV_DELAY_MS } from "@jackioh/server-config";

import { navigate } from "./navigate.ts";

/**
 * Go to `target` once, `MATCH_FOUND_NAV_DELAY_MS` after it is set, so the "found" status paints
 * first (§9.4). A new target supersedes the last one still waiting, and clearing the target (or
 * unmounting) before the beat navigates nowhere. `onArrive` runs just before the move, for the
 * call sites that clear their "found" announcement with it; it never re-arms the timer.
 */
export function useFoundNavigation(target: string | null, onArrive?: () => void): void {
  const arrival = useRef(onArrive);
  useLayoutEffect(() => {
    arrival.current = onArrive;
  }, [onArrive]);

  useEffect(() => {
    if (target === null) return;
    const timer = window.setTimeout(() => {
      arrival.current?.();
      navigate(target);
    }, MATCH_FOUND_NAV_DELAY_MS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [target]);
}
