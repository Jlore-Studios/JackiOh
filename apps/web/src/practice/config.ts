// Browser-only practice constants; AI handicaps stay engine-owned (rule 9, §9.9).

import type { Difficulty } from "@jackioh/engine/config";

import { FX_LETHAL_LEAD_MAX_MS, FX_RESULT_MS } from "../fx/constants.ts";

/** Prompt answers use their own gap. */
export type PracticePacing = {
  firstActionMs: number;
  actionGapMs: number;
  promptAnswerMs: number;
  /** R200: delay the result dialog until game-over effects finish; absent opens at once. */
  resultDelayMs?: number;
};

/** Gaps from board idle so effects finish before the next action; first actions wait longest. */
export const PRACTICE_PACING: PracticePacing = {
  firstActionMs: 800,
  actionGapMs: 550,
  promptAnswerMs: 450,
  resultDelayMs: FX_LETHAL_LEAD_MAX_MS + FX_RESULT_MS,
};

/** Bounds a forgotten voice hold. */
export const PRACTICE_VOICE_HOLD_MAX_MS = 4000;

/** Bounds a forgotten showcase hold. */
export const PRACTICE_SHOWCASE_HOLD_MAX_MS = 4000;

export const PRACTICE_PACING_REDUCED: PracticePacing = { firstActionMs: 150, actionGapMs: 150, promptAnswerMs: 100 };

/** E2E only, guarded outside production. */
export const PRACTICE_PACING_FAST: PracticePacing = { firstActionMs: 0, actionGapMs: 30, promptAnswerMs: 0 };

// The AI's clock cap (PRACTICE_AI_CLOCK_MS, R2575000) and the lethal hint's (PRACTICE_LETHAL_HINT_CLOCK_MS,
// R2102000) are in `crates/shared/src/config.rs`.

/** Read and written inside try/catch. */
export const PRACTICE_SETUP_KEY = "jackioh.practice.setup";

export const PRACTICE_DEFAULT_DIFFICULTY: Difficulty = "easy";

/**
 * R2777003: the one tier the player's statistics (R639) count. Easy plays the AI on a person's resources
 * (§9.9, R180); Medium and Hard hand it more, which would pull win rates down for a reason not the player's cards.
 */
export const PRACTICE_TALLY_DIFFICULTY: Difficulty = "easy";

export const PRACTICE_SEED_BYTES = 4;

export const PRACTICE_SEED_MAX_LENGTH = 64;

/** R2882000: today's deal's seed is this and its UTC day, `daily-YYYY-MM-DD`. */
export const DAILY_DEAL_SEED_PREFIX = "daily-";

/** R2882000: a UTC day in ms; days since 1970-01-01 set the human's seat on today's deal. */
export const DAILY_DEAL_DAY_MS = 86_400_000;

export const PRACTICE_RESULT_PARTICLES = 18;

/** R768: kept games the worker holds folded, so reopening one folds it no second time. */
export const PRACTICE_REPLAYS_CACHED = 5;

/** R923001: the most cards the sandbox's search shows at once. */
export const SANDBOX_RESULTS_MAX = 24;
