// The Duos client's own numbers (rule 9): pacing and presentation, never a rule.

/** How long the card bar (B62, B64) stays once the pointer has left its card, so the pointer can reach it. */
export const DUOS_HOVER_GRACE_MS = 350;

/** The pings a board keeps, newest last; anything older faded long ago (PING_SHOW_MS). */
export const DUOS_PINGS_KEPT = 16;

export const DUOS_CLOCK_TICK_MS = 250;

/** Device key for the Both boards choice (R2095000). */
export const DUOS_BOTH_KEY = "jackioh.duos.both";
