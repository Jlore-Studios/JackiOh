// The dashboard's only self-refresh: `usePoll(read, everyMs)` runs `read` every
// `everyMs` while the tab is shown and used, and a `Paused` control resumes it.
// R3576000 R4691001: the hidden and idle waits are the site client's own
// (`HIDDEN_QUIET_MS`, `IDLE_QUIET_MS` through `wire.ts`, CLAUDE.md rule 9), so a
// tab left open lets its server sleep as the site's own tabs do.

import { useCallback, useEffect, useRef, useState, type ReactElement } from "react";

import { testids } from "./testids.ts";
import { HIDDEN_QUIET_MS, IDLE_QUIET_MS } from "./wire.ts";

/** The input that counts as using the tab, as the site's `game/idle.ts` reads it. */
const INPUT_EVENTS = ["pointerdown", "pointermove", "keydown", "wheel", "touchstart"] as const;

export type PollControls = {
  /** True once a hidden or idle spell pauses the poll; the view shows `Paused`. */
  paused: boolean;
  /** Reads once and restarts the poll, clearing a pause. */
  refresh: () => void;
  /** Clears everything permanently; no further read issues (the Live tab's stop, #6023). */
  stop: () => void;
};

/** "Paused. Click to refresh": the view shows it while `usePoll`'s `paused` is true. */
export function Paused({ refresh }: { refresh: () => void }): ReactElement {
  return (
    <button type="button" data-testid={testids.paused} onClick={refresh}>
      Paused. Click to refresh
    </button>
  );
}

const isHidden = (): boolean =>
  typeof document !== "undefined" && document.visibilityState === "hidden";

/** Runs `read` every `everyMs` while shown and used; see the module header. */
export function usePoll(read: () => Promise<unknown> | unknown, everyMs: number): PollControls {
  const readRef = useRef(read);
  const [paused, setPaused] = useState(false);
  const inFlight = useRef(false);
  const stopped = useRef(false);
  const pollTimer = useRef<ReturnType<typeof setInterval> | null>(null);
  const hiddenTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const idleTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const hiddenPaused = useRef(false);
  const idlePaused = useRef(false);

  useEffect(() => {
    readRef.current = read;
  }, [read]);

  const showPaused = useCallback(() => {
    setPaused(hiddenPaused.current || idlePaused.current);
  }, []);

  const doRead = useCallback(() => {
    if (stopped.current || inFlight.current) return;
    inFlight.current = true;
    let result: Promise<unknown> | unknown;
    try {
      result = readRef.current();
    } catch {
      inFlight.current = false;
      return;
    }
    if (result instanceof Promise) {
      result.then(
        () => {
          inFlight.current = false;
        },
        () => {
          inFlight.current = false;
        },
      );
    } else {
      inFlight.current = false;
    }
  }, []);

  const clearPoll = useCallback(() => {
    if (pollTimer.current !== null) clearInterval(pollTimer.current);
    pollTimer.current = null;
  }, []);

  const startPoll = useCallback(() => {
    clearPoll();
    if (stopped.current) return;
    pollTimer.current = setInterval(() => {
      if (isHidden() || idlePaused.current) return;
      doRead();
    }, everyMs);
  }, [clearPoll, doRead, everyMs]);

  const clearHiddenTimer = useCallback(() => {
    if (hiddenTimer.current !== null) clearTimeout(hiddenTimer.current);
    hiddenTimer.current = null;
  }, []);

  const clearIdleTimer = useCallback(() => {
    if (idleTimer.current !== null) clearTimeout(idleTimer.current);
    idleTimer.current = null;
  }, []);

  const armIdle = useCallback(() => {
    clearIdleTimer();
    if (stopped.current) return;
    idleTimer.current = setTimeout(() => {
      idleTimer.current = null;
      if (stopped.current || idlePaused.current) return;
      idlePaused.current = true;
      clearPoll();
      showPaused();
    }, IDLE_QUIET_MS);
  }, [clearIdleTimer, clearPoll, showPaused]);

  const refresh = useCallback(() => {
    if (stopped.current) return;
    doRead();
    if (isHidden()) {
      // A hidden tab stays paused; the visible handler resumes it.
      return;
    }
    idlePaused.current = false;
    hiddenPaused.current = false;
    clearHiddenTimer();
    setPaused(false);
    startPoll();
    armIdle();
  }, [armIdle, clearHiddenTimer, doRead, startPoll]);

  const stop = useCallback(() => {
    stopped.current = true;
    clearPoll();
    clearHiddenTimer();
    clearIdleTimer();
    hiddenPaused.current = false;
    idlePaused.current = false;
    setPaused(false);
  }, [clearHiddenTimer, clearIdleTimer, clearPoll]);

  useEffect(() => {
    // Fresh refs on mount are already clear; `stop()` stays permanent for this
    // instance, so the effect never resets it (no synchronous setState here).
    const onInput = (): void => {
      if (stopped.current) return;
      const wasIdle = idlePaused.current;
      armIdle();
      if (!wasIdle) return;
      if (isHidden()) return;
      idlePaused.current = false;
      showPaused();
      doRead();
      startPoll();
    };

    const onVisibility = (): void => {
      if (stopped.current) return;
      if (isHidden()) {
        clearHiddenTimer();
        hiddenTimer.current = setTimeout(() => {
          hiddenTimer.current = null;
          if (stopped.current || !isHidden() || hiddenPaused.current) return;
          hiddenPaused.current = true;
          clearPoll();
          showPaused();
        }, HIDDEN_QUIET_MS);
        return;
      }
      clearHiddenTimer();
      const wasHidden = hiddenPaused.current;
      hiddenPaused.current = false;
      if (idlePaused.current) {
        // Idle still holds the poll; the next input resumes it.
        showPaused();
        return;
      }
      // Visible re-reads once and the pace starts over, whether it went quiet or only glanced away.
      // Looking at the tab counts as using it (the site's `game/idle.ts`), so the idle clock restarts too.
      doRead();
      startPoll();
      armIdle();
      if (wasHidden) showPaused();
    };

    for (const name of INPUT_EVENTS) {
      window.addEventListener(name, onInput, { capture: true, passive: true });
    }
    document.addEventListener("visibilitychange", onVisibility);
    startPoll();
    armIdle();
    if (isHidden()) onVisibility();

    return () => {
      for (const name of INPUT_EVENTS) {
        window.removeEventListener(name, onInput, { capture: true });
      }
      document.removeEventListener("visibilitychange", onVisibility);
      clearPoll();
      clearHiddenTimer();
      clearIdleTimer();
    };
  }, [armIdle, clearHiddenTimer, clearIdleTimer, clearPoll, doRead, showPaused, startPoll]);

  return { paused, refresh, stop };
}
