// The puzzles' REST surface (#8351, §17.8-§17.15). A guest sends no credential (R8356004); an account goes through
// the tab's session. Rule 7: verdicts, ratings and counts shown for an account are the server's.

import type { Action } from "@jackioh/shared";

import type { Puzzle } from "../wire/generated/Puzzle.ts";
import type { PuzzleVerdict } from "../wire/generated/PuzzleVerdict.ts";
import type { PickedTier } from "../puzzles/config.ts";
import { forgetOwnedCosmetics as forgetSessionCosmetics } from "../cards/ownedFullArt.ts";
import { apiRequest, forgetOwnedCosmetics, keptGet, keptPaths } from "./api.ts";
import { sessionRequest, withSession } from "./gate.ts";

/** Who asks: an active account, or a guest, whose tries leave nothing stored. */
export type Puzzler = "account" | "guest";

type Asked = { method?: "POST" | "DELETE"; body?: unknown; idempotencyKey?: string };

function ask<T>(who: Puzzler, path: string, options: Asked = {}): Promise<T> {
  return who === "account" ? sessionRequest<T>(path, options) : apiRequest<T>(path, options);
}

export type TierCounts = Record<PickedTier, number>;
export type RatingMove = { before: number; after: number };

/** `GET /api/puzzles/next`. */
export type NextPuzzle = { puzzle: Puzzle; rating: number };

/** `GET /api/puzzles/me` (R8360000). */
export type OwnPuzzles = {
  rating: number;
  rated: number;
  battleRating: number;
  battleGames: number;
  solved: TierCounts;
  dailies: TierCounts;
  rushBest: TierCounts & { mixed: number };
  streak: number;
  hallSolved: number;
};

export type AttemptMode = "infinite" | "daily" | "hall";

/** `POST /api/puzzles/attempts`; the ratings are null when the attempt moved none. */
export type AttemptAnswer = {
  verdict: PuzzleVerdict;
  rated: boolean;
  counted: boolean;
  tooFast: boolean;
  rating: RatingMove | null;
  puzzleRating: RatingMove | null;
  solved: TierCounts | null;
  /** R8366003: the card backs the solve earned, by cosmetic id. */
  granted: string[];
};

export type DailyPuzzleState = "unattempted" | "failed" | "solved";

/** `GET /api/puzzles/daily`; `puzzle` null while it is still being made. */
export type DailyPuzzles = {
  day: string;
  puzzles: { tier: PickedTier; puzzle: Puzzle | null; state: DailyPuzzleState }[];
};

/** `GET /api/puzzles/:id/solution`. */
export type PuzzleSolution = { puzzleId: string; log: Action[]; finalHash: string };

/** 503 when no puzzle of the tier is ready. */
export function getNextPuzzle(who: Puzzler, tier: PickedTier): Promise<NextPuzzle> {
  return ask<NextPuzzle>(who, `/api/puzzles/next?tier=${tier}`);
}

export function getOwnPuzzles(): Promise<OwnPuzzles> {
  return sessionRequest<OwnPuzzles>("/api/puzzles/me");
}

/** Today's by default; 404 for a past day that never got a puzzle. */
export function getDailyPuzzles(who: Puzzler, day: string | null): Promise<DailyPuzzles> {
  return ask<DailyPuzzles>(who, day === null ? "/api/puzzles/daily" : `/api/puzzles/daily?day=${encodeURIComponent(day)}`);
}

/**
 * `answer`; when it says a cosmetic was granted, both copies of what the account owns are dropped: the kept
 * read (R3206000), then the session's answer the Collection draws from (R1955000).
 */
async function granting<T extends { granted: string[] }>(who: Puzzler, asked: Promise<T>): Promise<T> {
  const answer = await asked;
  if (who === "account" && answer.granted.length > 0) {
    await withSession((token) => {
      forgetOwnedCosmetics(token);
      // After the kept read: each mounted provider reads again at once.
      forgetSessionCosmetics();
      return Promise.resolve();
    });
  }
  return answer;
}

/**
 * 409 once the puzzle was retired. `key` is the try's `Idempotency-Key`, the same on each send of it, so a
 * try the server stored answers as it did (R9529000); null for a guest.
 */
export function sendAttempt(
  who: Puzzler,
  attempt: { puzzleId: string; mode: AttemptMode; log: readonly Action[]; clientMs: number },
  key: string | null,
): Promise<AttemptAnswer> {
  const options: Asked = { method: "POST", body: attempt, ...(key === null ? {} : { idempotencyKey: key }) };
  return granting(who, ask<AttemptAnswer>(who, "/api/puzzles/attempts", options));
}

/** `GET /api/puzzles/hall` (#8366, §17.15): the Hall of Fame in order. */
export type PuzzleHall = {
  puzzles: { title: string; puzzle: Puzzle; solved: boolean }[];
  /** 0 for a guest. */
  solved: number;
  /** The card backs, and how many solves earn each. */
  rewards: { cosmeticId: string; at: number }[];
  /** Card backs this read granted, earned before it. */
  granted: string[];
};

export function getPuzzleHall(who: Puzzler): Promise<PuzzleHall> {
  return granting(who, ask<PuzzleHall>(who, "/api/puzzles/hall"));
}

/** An account's only, and only after an attempt (404 before); no later solve of that puzzle counts.
 * R8366002: 409 for a Hall of Fame puzzle the account has not solved. */
export function getSolution(puzzleId: string): Promise<PuzzleSolution> {
  return sessionRequest<PuzzleSolution>(`/api/puzzles/${encodeURIComponent(puzzleId)}/solution`);
}

// Puzzle Rush (§17.11). An account's only, but for a guest's next puzzle.

export type RushKind = PickedTier | "mixed";

/** A run as the server holds it: `k` numbers the puzzle dealt, every time is on the server's clock `now` (R8361000). */
export type RushRun = {
  id: string;
  rush: RushKind;
  k: number;
  score: number;
  strikes: number;
  now: number;
  startedAt: number;
  deadline: number;
  finishedAt: number | null;
  /** Null once the run is over, before a battle starts, or while none can be dealt. */
  puzzle: Puzzle | null;
};

export type RushAnswer = RushRun & { verdict: PuzzleVerdict; tooFast: boolean };

/** Ends the player's open run, if any. 503 with no puzzle to deal. */
export function startRush(rush: RushKind): Promise<RushRun> {
  return sessionRequest<RushRun>("/api/puzzles/rush", { method: "POST", body: { rush } });
}

/** R10637004: the next puzzle of a Rush the page keeps, for a guest; `dealt` names the ones it had. 503 when none is left. */
export async function getGuestRushPuzzle(rush: RushKind, dealt: readonly string[]): Promise<Puzzle> {
  const query = new URLSearchParams({ rush, dealt: dealt.join(",") });
  const { puzzle } = await apiRequest<{ puzzle: Puzzle }>(`/api/puzzles/next?${query.toString()}`);
  return puzzle;
}

export function getRush(id: string): Promise<RushRun> {
  return sessionRequest<RushRun>(`/api/puzzles/rush/${encodeURIComponent(id)}`);
}

/** 409 when the run has moved on, ended, or lost that puzzle: read it again. */
export function answerRush(id: string, k: number, log: readonly Action[]): Promise<RushAnswer> {
  return sessionRequest<RushAnswer>(`/api/puzzles/rush/${encodeURIComponent(id)}/submit`, { method: "POST", body: { k, log } });
}

/** `name` null once the account is deleted. */
export type BattleSide = { name: string | null; score: number; strikes: number; finished: boolean };

export type RushBattle = {
  id: string;
  kind: "friend" | "rated";
  state: "playing" | "over";
  now: number;
  startsAt: number;
  deadline: number;
  you: BattleSide & { runId: string };
  opponent: BattleSide;
  /** R8361001: a friend battle's other player. */
  friendId: string | null;
  result: "win" | "loss" | "draw" | null;
  rating: RatingMove | null;
};

export function getRushBattle(id: string): Promise<RushBattle> {
  return sessionRequest<RushBattle>(`/api/puzzles/battles/${encodeURIComponent(id)}`);
}

export type RushQueue = { state: "waiting" | "matched"; battleId: string | null };

/** Enters the rated queue, or stays in it: asked again every `RUSH_BATTLE_POLL_MS` (R8359003). */
export function askRushQueue(): Promise<RushQueue> {
  return sessionRequest<RushQueue>("/api/puzzles/battles/queue", { method: "POST" });
}

/** 409 while the player's battle is being made. */
export async function leaveRushQueue(): Promise<void> {
  await sessionRequest<null>("/api/puzzles/battles/queue", { method: "DELETE" });
}

/** #8362, §17.13: what a leaderboard ranks, in the switch's order. */
export type PuzzleBoardKind = "rating" | "solved" | "daily" | "rush" | "battle";
/** All is the sum of the tiers, or Mixed for Puzzle Rush. */
export type PuzzleBoardTab = "all" | PickedTier;

/** `GET /api/puzzles/leaderboards`; `you` is null for a guest. */
export type PuzzleBoard = {
  board: PuzzleBoardKind;
  tab: PuzzleBoardTab;
  rows: { profileId: string; username: string; rank: number; value: number; you: boolean }[];
  /** The next page's `after`, null on the last. */
  nextAfter: string | null;
  /** `rank` is null while the board does not list the player, `needed` the rated games it still waits for. */
  you: { username: string; rank: number | null; value: number; needed: number } | null;
};

/** R2125000: a page read lately is drawn from what was kept. */
export function getPuzzleBoard(who: Puzzler, board: PuzzleBoardKind, tab: PuzzleBoardTab, after: string | null): Promise<PuzzleBoard> {
  const query = new URLSearchParams({ board, tab });
  if (after !== null) query.set("after", after);
  const path = `${keptPaths.puzzleBoards}?${query.toString()}`;
  return who === "account" ? withSession((token) => keptGet<PuzzleBoard>(path, token)) : keptGet<PuzzleBoard>(path, null);
}
