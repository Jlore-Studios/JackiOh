// Game-log history (SPEC §10.10, R745) joins each viewer's event window (§10.8, R168).
// It retains event-time wording and faces—not instance ids—so no card is followed into a hidden zone (R97, R223).
// Per-viewer histories preserve redaction; reconnects or missed windows add a gap (§9.5).
// Presentation only: nothing reaches the engine, view or wire (CLAUDE.md rule 7).

import { useState } from "react";

import type { GameEvent, PlayerId, PlayerView } from "@jackioh/shared";

import type { FaceModel } from "../cards/index.ts";
import type { RichText } from "../wire/generated/RichText.ts";
import { newEventsSince } from "./animations.ts";
import { LOG_HISTORY_LIMIT } from "./config.ts";
import { gapLine } from "./logLines.ts";

/** A line as the log keeps it: the words the log wrote for it (jackioh-shared, `logLines.ts`) and the face of the card it opens. */
export type LoggedLine = {
  /** The event's type, or `gap`. */
  readonly type: string;
  readonly text: RichText;
  readonly face: FaceModel | null;
};
export type KeptLine = LoggedLine & { readonly key: string };
export type SeatLog = {
  readonly events: readonly GameEvent[];
  readonly window: readonly { readonly key: string; readonly line: KeptLine | null }[];
  readonly kept: readonly KeptLine[];
  readonly next: number;
};
export type LogHistory = {
  readonly view: PlayerView | null;
  readonly seats: Readonly<Partial<Record<PlayerId, SeatLog>>>;
};
export const EMPTY_LOG_HISTORY: LogHistory = { view: null, seats: {} };
export type ViewerLog = { readonly kept: readonly KeptLine[]; readonly keys: readonly string[] };

/** R745: the line that says events may be missing, as the log wrote it (jackioh-shared). */
function gapEntry(key: string): KeptLine {
  const gap = gapLine();
  return { key, type: gap.event, text: gap.text, face: null };
}

export function advanceLogHistory(
  history: LogHistory,
  view: PlayerView,
  keep: (event: GameEvent) => LoggedLine | null,
): LogHistory {
  if (history.view === view) return history;
  // A view with no result after one with a result is a new game (as stats/useGameStats.ts reads it).
  const seats: LogHistory["seats"] =
    history.view !== null && history.view.result !== null && view.result === null ? {} : history.seats;
  const seat = view.viewer;
  const before = seats[seat];
  let next = before?.next ?? 0;
  const key = (): string => {
    const made = `${seat}-${String(next)}`;
    next += 1;
    return made;
  };
  const arrive = (event: GameEvent): SeatLog["window"][number] => {
    const made = key();
    const line = keep(event);
    return { key: made, line: line === null ? null : { ...line, key: made } };
  };
  if (before === undefined) {
    const window = view.events.map(arrive);
    return { view, seats: { ...seats, [seat]: { events: view.events, window, kept: [], next } } };
  }
  const fresh = newEventsSince(before.events, view.events);
  const overlap = view.events.length - fresh.length;
  const left = before.events.length - overlap;
  const joined = overlap > 0 || before.events.length === 0 || view.events.length === 0;
  const gap: KeptLine[] = joined ? [] : [gapEntry(key())];
  const kept = [
    ...before.kept,
    ...before.window.slice(0, left).flatMap((entry) => (entry.line === null ? [] : [entry.line])),
    ...gap,
  ].slice(-LOG_HISTORY_LIMIT);
  const window = [...before.window.slice(left), ...fresh.map(arrive)];
  return { view, seats: { ...seats, [seat]: { events: view.events, window, kept, next } } };
}

/** Null for a log with no window to join (logSteps.ts): it keeps nothing. */
export function useLogHistory(view: PlayerView | null, keep: (event: GameEvent) => LoggedLine | null): ViewerLog {
  const [history, setHistory] = useState<LogHistory>(EMPTY_LOG_HISTORY);
  const current = view === null ? history : advanceLogHistory(history, view, keep);
  // Set while rendering, as Game.tsx resets its concede question: React re-renders before committing.
  if (current !== history) setHistory(current);
  const seat = view === null ? undefined : current.seats[view.viewer];
  return { kept: seat?.kept ?? [], keys: seat?.window.map((entry) => entry.key) ?? [] };
}
