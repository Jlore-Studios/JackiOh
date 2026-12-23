// Puzzles' REST surface (#8360, SPEC §17.8–§17.10; the shapes are `crates/server/src/puzzles/`'s). Rule 7: the server
// picks, judges and rates. A `null` token is a guest's: no credential goes with the request (R8356004), so only the
// routes a guest may call take one.

import type { Action } from "@jackioh/shared";

import type { Puzzle } from "../wire/generated/Puzzle.ts";
import type { PuzzleVerdict } from "../wire/generated/PuzzleVerdict.ts";
import { apiRequest } from "./api.ts";
import { sessionRequest } from "./gate.ts";

/** §17.8: the tiers a player picks among; the Hall of Fame's puzzles are served elsewhere. */
export type PlayTier = "easy" | "medium" | "hard";

export type TierCounts = Record<PlayTier, number>;

/** `GET /api/puzzles/next?tier=`; `rating` is the account's, null for a guest. */
export type NextPuzzle = { puzzle: Puzzle; rating: number | null };

export type DailyState = "unattempted" | "failed" | "solved";

/** `GET /api/puzzles/daily[?day=]`. `puzzle` null: still being made today, or never made for a past day. */
export type DailyPuzzles = { day: string; puzzles: { tier: PlayTier; puzzle: Puzzle | null; state: DailyState }[] };

export type PuzzleAttemptMode = "infinite" | "daily";

export type RatingMove = { before: number; after: number };

/** `POST /api/puzzles/attempts`. */
export type PuzzleAttempt = {
  verdict: PuzzleVerdict;
  rated: boolean;
  counted: boolean;
  /** Faster than a person plays it: judged, neither counted nor rated. */
  tooFast: boolean;
  rating: RatingMove | null;
  puzzleRating: RatingMove | null;
  solved: TierCounts | null;
};

/** `GET /api/puzzles/:id/solution`. */
export type PuzzleSolution = { puzzleId: string; log: Action[]; finalHash: string };

/** R8360001: `GET /api/puzzles/me`. */
export type PuzzleStanding = {
  rating: number;
  rated: number;
  solved: TierCounts;
  dailies: TierCounts;
  streak: number;
  rushBest: TierCounts & { mixed: number };
  battleRating: number;
  battleGames: number;
};

const part = encodeURIComponent;

/** Whose request it is: the account's session, or a guest's with no credential. */
function asCaller<T>(signedIn: boolean, path: string, signal?: AbortSignal): Promise<T> {
  return signedIn ? sessionRequest<T>(path, { signal }) : apiRequest<T>(path, { token: null, signal });
}

/** 503 with no puzzle ready in the tier, 429 for a guest past the hour's puzzles. */
export function getNextPuzzle(tier: PlayTier, signedIn: boolean, signal?: AbortSignal): Promise<NextPuzzle> {
  return asCaller<NextPuzzle>(signedIn, `/api/puzzles/next?tier=${part(tier)}`, signal);
}

/** Today's by the server's clock with no `day`; 404 for a past day nobody opened. */
export function getDailyPuzzles(day: string | null, signedIn: boolean, signal?: AbortSignal): Promise<DailyPuzzles> {
  return asCaller<DailyPuzzles>(signedIn, day === null ? "/api/puzzles/daily" : `/api/puzzles/daily?day=${part(day)}`, signal);
}

/** The signed-in player's; a guest's Submit is judged in the browser alone. 409 once the puzzle was retired. */
export function postPuzzleAttempt(attempt: { puzzleId: string; mode: PuzzleAttemptMode; log: readonly Action[]; clientMs: number }): Promise<PuzzleAttempt> {
  return sessionRequest<PuzzleAttempt>("/api/puzzles/attempts", { method: "POST", body: attempt });
}

/** 404 before an attempt; a solve after it counts for nothing (R8356001). */
export function getPuzzleSolution(puzzleId: string): Promise<PuzzleSolution> {
  return sessionRequest<PuzzleSolution>(`/api/puzzles/${part(puzzleId)}/solution`);
}

export function getPuzzleStanding(signal?: AbortSignal): Promise<PuzzleStanding> {
  return sessionRequest<PuzzleStanding>("/api/puzzles/me", { signal });
}
