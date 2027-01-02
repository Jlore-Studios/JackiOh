// Battlegrounds puzzles' REST surface (#9973, §18.15), beside the card game's (`puzzles.ts`) and shaped as its is.
// Rule 7: verdicts, ratings and counts are the server's.

import type { BgAction, BgPuzzle } from "@jackioh/run";

import type { BgPuzzleVerdict } from "../wire/generated/BgPuzzleVerdict.ts";
import type { PickedTier } from "../puzzles/config.ts";
import { apiRequest } from "./api.ts";
import { sessionRequest } from "./gate.ts";
import type { DailyPuzzleState, Puzzler, RatingMove, TierCounts } from "./puzzles.ts";

const BASE = "/api/battlegrounds/puzzles";

type Asked = { method?: "POST"; body?: unknown; idempotencyKey?: string };

function ask<T>(who: Puzzler, path: string, options: Asked = {}): Promise<T> {
  return who === "account" ? sessionRequest<T>(`${BASE}${path}`, options) : apiRequest<T>(`${BASE}${path}`, options);
}

export type BgPuzzleShown = { id: string; tier: PickedTier; rating: number; puzzle: BgPuzzle };

/** `rating` is null for a guest. */
export type NextBgPuzzle = { puzzle: BgPuzzleShown; rating: number | null };

export type DailyBgPuzzles = {
  day: string;
  puzzles: { tier: PickedTier; puzzle: BgPuzzleShown | null; state: DailyPuzzleState }[];
};

export type OwnBgPuzzles = { rating: number; rated: number; solved: TierCounts; dailies: TierCounts; streak: number; hallSolved: number };

/** The ratings are null when the attempt moved none. */
export type BgAttemptAnswer = {
  verdict: BgPuzzleVerdict;
  rated: boolean;
  counted: boolean;
  tooFast: boolean;
  rating: RatingMove | null;
  puzzleRating: RatingMove | null;
  solved: TierCounts | null;
};

/** 503 when no puzzle of the tier is ready. */
export function getNextBgPuzzle(who: Puzzler, tier: PickedTier): Promise<NextBgPuzzle> {
  return ask<NextBgPuzzle>(who, `/next?tier=${tier}`);
}

/** Today's by default; 404 for a past day that never got a puzzle. */
export function getDailyBgPuzzles(who: Puzzler, day: string | null): Promise<DailyBgPuzzles> {
  return ask<DailyBgPuzzles>(who, day === null ? "/daily" : `/daily?day=${encodeURIComponent(day)}`);
}

export function getOwnBgPuzzles(): Promise<OwnBgPuzzles> {
  return sessionRequest<OwnBgPuzzles>(`${BASE}/me`);
}

/** 409 once the rules the puzzle was made under have changed. `key` is the try's own on each send of it (R9529000), null for a guest. */
export function sendBgAttempt(
  who: Puzzler,
  attempt: { puzzle: BgPuzzleShown; log: readonly BgAction[]; clientMs: number },
  key: string | null,
): Promise<BgAttemptAnswer> {
  const { puzzle, log, clientMs } = attempt;
  const body = { puzzleId: puzzle.id, version: puzzle.puzzle.version, log, clientMs };
  return ask<BgAttemptAnswer>(who, "/attempts", { method: "POST", body, ...(key === null ? {} : { idempotencyKey: key }) });
}

/** `GET …/hall` (#9975, R9975001): Battlegrounds' Hall of Fame in order, with English titles and hints. `solved` is 0 for a guest. */
export type BgPuzzleHall = { puzzles: { title: string; hint: string; solved: boolean; puzzle: BgPuzzleShown }[]; solved: number };

export function getBgPuzzleHall(who: Puzzler): Promise<BgPuzzleHall> {
  return ask<BgPuzzleHall>(who, "/hall");
}

/** Unrated. 409 as `sendBgAttempt`'s, and no key: a solve is kept once however often it is sent. */
export function sendBgHallAttempt(who: Puzzler, { puzzle, log, clientMs }: { puzzle: BgPuzzleShown; log: readonly BgAction[]; clientMs: number }): Promise<BgAttemptAnswer> {
  return ask<BgAttemptAnswer>(who, "/hall/attempts", { method: "POST", body: { puzzleId: puzzle.id, version: puzzle.puzzle.version, log, clientMs } });
}

/** An account's only: 409 until it has solved that puzzle. */
export async function getBgHallSolution(puzzleId: string): Promise<BgAction[]> {
  return (await sessionRequest<{ log: BgAction[] }>(`${BASE}/hall/${encodeURIComponent(puzzleId)}/solution`)).log;
}

/** An account's only, and only after an attempt (404 before); no later solve of that puzzle counts. */
export async function getBgSolution(puzzleId: string): Promise<BgAction[]> {
  return (await sessionRequest<{ log: BgAction[] }>(`${BASE}/${encodeURIComponent(puzzleId)}/solution`)).log;
}
