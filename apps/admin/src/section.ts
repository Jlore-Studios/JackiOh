// Shared by every section: `run` sends one request at a time to the status line, and each success moves
// `revision` so every section reads again.

import { useCallback, useEffect, useState } from "react";

import { messageOf, type AdminApi } from "./api.ts";
import { useAuthLoss } from "./authLoss.ts";

export type Run = (action: () => Promise<string>) => void;

export type SectionProps = { api: AdminApi; revision: number; working: boolean; run: Run };

/** The last answer stays while the next is out; `retry` asks again with the same `load`. */
export type Read<T> = { value: T | null; error: string | null; retry: () => void };

/** Reads with `load` (a `useCallback`), and again when `revision` moves or on `retry`. A 401 or 403 goes to `authLoss.ts`. */
export function useRead<T>(load: () => Promise<T>, revision: number): Read<T> {
  const [state, setState] = useState<Omit<Read<T>, "retry">>({ value: null, error: null });
  const [round, setRound] = useState(0);
  const retry = useCallback(() => {
    setRound((count) => count + 1);
  }, []);
  const reportAuthLoss = useAuthLoss();
  useEffect(() => {
    let live = true;
    load().then(
      (value) => {
        if (live) setState({ value, error: null });
      },
      (cause: unknown) => {
        if (!live || reportAuthLoss(cause)) return;
        setState((previous) => ({ value: previous.value, error: messageOf(cause) }));
      },
    );
    return () => {
      live = false;
    };
  }, [load, revision, round, reportAuthLoss]);
  return { ...state, retry };
}

/** A volatility's scale is far smaller. */
export const SHOWN_DECIMALS = 2;
export const VOLATILITY_DECIMALS = 4;

/** No grouping, no trailing zeros. */
export function shown(value: number, decimals: number = SHOWN_DECIMALS): string {
  return String(Number(value.toFixed(decimals)));
}

export function when(ms: number): string {
  return new Date(ms).toLocaleString("en-US", { timeZone: "UTC" });
}

/** A number field's usable value: `undefined` for an empty, whitespace-only, or non-numeric field
 * (no value to send); otherwise the typed number. A typed value that is out of range still
 * returns, since the server decides and its refusal is shown word for word. */
export function usableNumber(value: string): number | undefined {
  if (value.trim() === "") return undefined;
  const parsed = Number(value);
  return Number.isNaN(parsed) ? undefined : parsed;
}

/** A date field's UTC bound: `ms` is `undefined` for an empty field (no bound); `"invalid"` for text that is not a date. */
export function dateBound(value: string): { ms: number | undefined } | "invalid" {
  const trimmed = value.trim();
  if (trimmed === "") return { ms: undefined };
  const parsed = Date.parse(`${trimmed}Z`);
  return Number.isNaN(parsed) ? "invalid" : { ms: parsed };
}

/** Plain text, never markup. */
export function json(value: unknown): string {
  return JSON.stringify(value) ?? "";
}

export function answered(answer: unknown): string {
  return `Done: ${json(answer)}`;
}
