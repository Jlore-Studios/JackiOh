// The Duos client's own numbers (rule 9): pacing and presentation, never a rule.

/** The pings a board keeps, newest last; anything older faded long ago (PING_SHOW_MS). */
export const DUOS_PINGS_KEPT = 16;

export const DUOS_CLOCK_TICK_MS = 1_000;

/**
 * How often the round alarm reads its deadline inside the warning (R439, R506): a 1 s cadence skips
 * beats on an off-second deadline, so the beat-feeding read stays fast while the display ticks slowly.
 */
export const DUOS_ALARM_TICK_MS = 250;

/** Device key for the Both boards choice (R2095000). */
export const DUOS_BOTH_KEY = "jackioh.duos.both";
