// What the replay player reads (#511, R768): pages of steps, each the seat's view; no log, seed or state (rule 7).

import type { ReplayRefusal, ReplayStep } from "@jackioh/engine";
import { isPortraitId } from "@jackioh/shared";

import type { SeatLoadouts } from "../cards/loadouts.ts";
import type { SeatPortraits } from "../game/contract.ts";
import { t } from "../i18n/i18n.ts";
import { messageOf } from "../net/errors.ts";
import { isRecord } from "../wire/json.ts";

/**
 * One replay, a page at a time; `total` is step 0 plus one per accepted action. A page holds 1 to `count`
 * steps from `from`; after a short page (a Glitch swap moved the viewer, or the engine's page ended early) the
 * next starts at `from + length`. A failed page rejects with a `ReplayFailure`. R1834003: an online source
 * answers the frozen loadouts (R1834002) so far, null before the first; others have none. R3976000: every
 * source answers the seats' portraits, null where it holds none, and the board then draws the default.
 */
export type ReplaySource = {
  readonly total: number;
  page(from: number, count: number): Promise<readonly ReplayStep[]>;
  loadouts?(): SeatLoadouts | null;
  portraits?(): SeatPortraits | null;
  /** R7859002: the seats a bot token drove, as the server marks them; null or absent when none. */
  automated?(): Readonly<Record<"p1" | "p2", boolean>> | null;
};

/** Steps in memory (#1160): a file from the player's own device, with its portraits (R3976000). */
export function memoryReplaySource(steps: readonly ReplayStep[], portraits: SeatPortraits | null = null): ReplaySource {
  const held = [...steps];
  return {
    total: held.length,
    page: (from, count) => Promise.resolve(held.slice(from, from + count)),
    portraits: () => portraits,
  };
}

/** R3976000: both seats' portraits, untrusted: null unless each names a known one. */
export function seatPortraitsOf(value: unknown): SeatPortraits | null {
  if (!isRecord(value) || !isPortraitId(value.p1) || !isPortraitId(value.p2)) return null;
  return { p1: value.p1, p2: value.p2 };
}

/** Why a replay cannot be shown: part 1's refusals (R768), `expired` (purged, or no longer kept) or `error`. */
export type ReplayFailureReason = ReplayRefusal | "expired" | "error";

/** A failed page, as `ApiRequestError` is a failed request: the reason, and a message for a debugger. */
export class ReplayFailure extends Error {
  readonly reason: ReplayFailureReason;

  constructor(reason: ReplayFailureReason, message: string = reason) {
    super(message);
    this.name = "ReplayFailure";
    this.reason = reason;
  }
}

export const REPLAY_FAILURE_TEXT: Record<Exclude<ReplayFailureReason, "error">, string> = {
  earlier_patch: "This game was played on an earlier patch.",
  rules_changed: "This game was played under older rules.",
  expired: "This replay has expired.",
};

export function replayFailureOf(cause: unknown): ReplayFailure {
  if (cause instanceof ReplayFailure) return cause;
  return new ReplayFailure("error", messageOf(cause));
}

export function replayFailureText(failure: ReplayFailure): string {
  return t(failure.reason === "error" ? failure.message : REPLAY_FAILURE_TEXT[failure.reason]);
}
