// `usePoll`, the one way a view refreshes by itself: it stops while nobody uses the tab, so a dashboard
// left open lets the server's container sleep. Hidden past `HIDDEN_QUIET_MS` or idle for `IDLE_QUIET_MS`,
// it pauses until the next input. The times are the site's (R3576000, R4691001).

import { useCallback, useEffect, useRef, useState, type ReactElement } from "react";

import { messageOf } from "./api.ts";
import type { Read } from "./section.ts";
import { testids } from "./testids.ts";
import { HIDDEN_QUIET_MS, IDLE_QUIET_MS } from "./wire.ts";

/** As the site's `game/idle.ts` counts input. */
const INPUT_EVENTS = ["pointerdown", "pointermove", "keydown", "wheel", "touchstart"] as const;

export type Poll<T> = Read<T> & { paused: boolean; refresh: () => void };

const hidden = (): boolean => document.visibilityState === "hidden";

/** `read` must be a `useCallback`: a new one starts over. */
export function usePoll<T>(read: () => Promise<T>, everyMs: number): Poll<T> {
  const [state, setState] = useState<Read<T>>({ value: null, error: null });
  const [paused, setPaused] = useState(false);
  const refreshNow = useRef<() => void>(() => undefined);

  useEffect(() => {
    let live = true;
    let out = false;
    let stopped = false;
    let lastInput = Date.now();
    let hiddenAt: number | null = hidden() ? Date.now() : null;
    let idleTimer: ReturnType<typeof setTimeout> | undefined;

    const pull = (): void => {
      if (out) return;
      out = true;
      read().then(
        (value) => {
          out = false;
          if (live) setState({ value, error: null });
        },
        (cause: unknown) => {
          out = false;
          if (live) setState((previous) => ({ value: previous.value, error: messageOf(cause) }));
        },
      );
    };
    const idle = (): boolean => Date.now() - lastInput >= IDLE_QUIET_MS;
    const pause = (): void => {
      stopped = true;
      setPaused(true);
    };
    // Shows Paused on time even when `everyMs` is long; the tick checks too.
    const armIdle = (): void => {
      clearTimeout(idleTimer);
      idleTimer = setTimeout(checkIdle, Math.max(0, lastInput + IDLE_QUIET_MS - Date.now()));
    };
    function checkIdle(): void {
      if (stopped || hiddenAt !== null) return;
      if (idle()) pause();
      else armIdle();
    }
    const active = (): void => {
      lastInput = Date.now();
      if (!stopped) return;
      stopped = false;
      setPaused(false);
      armIdle();
      pull();
    };
    const tick = (): void => {
      if (stopped || hiddenAt !== null) return;
      if (idle()) pause();
      else pull();
    };
    const onVisibility = (): void => {
      if (hidden()) {
        hiddenAt ??= Date.now();
        return;
      }
      if (hiddenAt === null) return;
      const away = Date.now() - hiddenAt;
      hiddenAt = null;
      if (stopped) return;
      if (away >= HIDDEN_QUIET_MS) {
        pause();
        return;
      }
      lastInput = Date.now();
      armIdle();
      pull();
    };

    if (hiddenAt === null) pull();
    armIdle();
    const timer = setInterval(tick, everyMs);
    for (const name of INPUT_EVENTS) window.addEventListener(name, active, { capture: true, passive: true });
    document.addEventListener("visibilitychange", onVisibility);
    refreshNow.current = () => {
      if (stopped) active();
      else pull();
    };
    return () => {
      live = false;
      clearInterval(timer);
      clearTimeout(idleTimer);
      for (const name of INPUT_EVENTS) window.removeEventListener(name, active, { capture: true });
      document.removeEventListener("visibilitychange", onVisibility);
      refreshNow.current = () => undefined;
      if (stopped) setPaused(false);
    };
  }, [read, everyMs]);

  const refresh = useCallback(() => {
    refreshNow.current();
  }, []);
  return { ...state, paused, refresh };
}

export function Paused({ poll }: { poll: Poll<unknown> }): ReactElement | null {
  if (!poll.paused) return null;
  return (
    <button type="button" className="paused" data-testid={testids.pollPaused} onClick={poll.refresh}>
      Paused. Click to refresh
    </button>
  );
}
