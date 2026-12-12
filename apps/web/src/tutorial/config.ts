// Tutorial numbers and keys (rule 9); the opponent handicap stays engine-owned (`AI_TUTORIAL`, R290).

import { PHONE_SHEET_QUERY } from "../breakpoints.ts";
import { PRACTICE_SHOWCASE_HOLD_MAX_MS } from "../practice/config.ts";

/** Retire stale non-final steps so a passed moment cannot strand the lesson. */
export const TUTORIAL_STEP_TURNS_MAX = 2;

/** R2205000: a shown moment's turns, one each for its question, nudge and pointed hint; then it expires (R314). */
export const TUTORIAL_MOMENT_TURNS_MAX = 3;

/** R2205000: the most "Got it" bubbles between two of the player's own moves; a find past it still reaches the Field guide. */
export const TUTORIAL_BUBBLES_PER_MOVE_MAX = 2;

/** localStorage record; `progress.ts` reads and writes it in try/catch. */
export const TUTORIAL_PROGRESS_KEY = "jackioh.tutorial.v1";

/** Any other stored version means no progress. */
export const TUTORIAL_PROGRESS_VERSION = 1;

export const COACH_RING_PAD_PX = 6;

export const COACH_VIEWPORT_MARGIN_PX = 8;

/** Re-measure animated or hovered cards, which need not emit a resize. */
export const COACH_TRACK_INTERVAL_MS = 250;

/** Dock on phone layouts so the bubble cannot cover board cards. */
export const COACH_DOCK_QUERY = PHONE_SHEET_QUERY;

/** Room for a floating bubble's title and actions. */
export const COACH_BUBBLE_MIN_HEIGHT_PX = 96;

/** Match the practice showcase cap so an uncleared mark cannot freeze the coach. */
export const COACH_SHOWCASE_WAIT_MAX_MS = PRACTICE_SHOWCASE_HOLD_MAX_MS;
