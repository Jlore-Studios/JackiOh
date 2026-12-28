// The replay player's numbers (#511); step and page sizes are the engine's (R768).

import { REPLAY_PAGE_STEPS } from "@jackioh/engine/config";

/** Play's pause after the board settles, at speed 1; R201's speed scales it. */
export const REPLAY_PLAY_GAP_MS = 700;

/** How many steps past the shown one are fetched ahead, so Play never waits on a page. */
export const REPLAY_PREFETCH_STEPS = REPLAY_PAGE_STEPS;

/** R768000: a result is written just after its last view, so the replay may answer "not finished" (409) for a
 * while; opening it, 1v1 or co-op, asks this many times in all. The wait between asks starts at
 * `REPLAY_OPEN_RETRY_MS` and doubles up to `REPLAY_OPEN_RETRY_MAX_MS` (31 s of waiting). */
export const REPLAY_OPEN_ATTEMPTS = 10;
export const REPLAY_OPEN_RETRY_MS = 1000;
export const REPLAY_OPEN_RETRY_MAX_MS = 4000;

// Sharing a replay as a GIF (#513, R513000).

/** Frames per second for an animation entry's pulse. */
export const REPLAY_GIF_FPS = 10;
/** The rate a clip over the byte cap is tried at last. */
export const REPLAY_GIF_FALLBACK_FPS = 5;
/** How long a step's board is held after its entries have played. */
export const REPLAY_GIF_STEP_HOLD_MS = 1000;
export const REPLAY_GIF_ENTRY_HOLD_MS = 400;
export const REPLAY_GIF_MAX_STEPS = 40;
export const REPLAY_GIF_MAX_SECONDS = 30;
/** A GIF over this many bytes is drawn smaller, then slower, then refused. */
export const REPLAY_GIF_MAX_BYTES = 8 * 1024 * 1024;
/** A download's object URL is let go this long after the click. */
export const REPLAY_GIF_REVOKE_MS = 60_000;

/** In pixels: wide for a screen, square for a feed. */
export const REPLAY_GIF_SIZES = {
  landscape: { width: 800, height: 450 },
  square: { width: 540, height: 540 },
} as const;

export type ReplayGifPreset = keyof typeof REPLAY_GIF_SIZES;

// Opening a downloaded replay file (#1160, R1141000): untrusted, so held to named caps.

/** Refused unread: a full game's views are single-digit megabytes. */
export const REPLAY_JSON_MAX_BYTES = 32 * 1024 * 1024;
/**
 * A replay file of more steps than this is refused; the turn cap (`TURN_CAP_PLAYER_TURNS`, 60) keeps a real
 * game to the low thousands.
 */
export const REPLAY_JSON_MAX_STEPS = 5000;
