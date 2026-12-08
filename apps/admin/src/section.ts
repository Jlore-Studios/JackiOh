// Shared by every section: `run` sends one request at a time to the status line, and each success moves
// `revision` so every section reads again.

import { useEffect, useState } from "react";

import { messageOf, type AdminApi } from "./api.ts";

export type Run = (action: () => Promise<string>) => void;

export type SectionProps = { api: AdminApi; revision: number; working: boolean; run: Run };

/** The last answer stays while the next is out. */
export type Read<T> = { value: T | null; error: string | null };

/** Reads with `load` (a `useCallback`, so it changes with what it reads) and again whenever `revision` moves. */
export function useRead<T>(load: () => Promise<T>, revision: number): Read<T> {
  const [state, setState] = useState<Read<T>>({ value: null, error: null });
  useEffect(() => {
    let live = true;
    load().then(
      (value) => {
        if (live) setState({ value, error: null });
      },
      (cause: unknown) => {
        if (live) setState((previous) => ({ value: previous.value, error: messageOf(cause) }));
      },
    );
    return () => {
      live = false;
    };
  }, [load, revision]);
  return state;
}

/** A volatility's scale is far smaller. */
export const SHOWN_DECIMALS = 2;
export const VOLATILITY_DECIMALS = 4;

/** No grouping, no trailing zeros. */
export function shown(value: number, decimals: number = SHOWN_DECIMALS): string {
  return String(Number(value.toFixed(decimals)));
}

export function when(ms: number): string {
  return new Date(ms).toLocaleString();
}

/** Plain text, never markup. */
export function json(value: unknown): string {
  return JSON.stringify(value) ?? "";
}

export function answered(answer: unknown): string {
  return `Done: ${json(answer)}`;
}
