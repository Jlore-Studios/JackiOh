// The numbers of the turn clock's last stretch (R439), and nothing else. CLAUDE.md rule 9: every
// number the urgent readout and the fuse use is named here. The clock's own lengths
// (`TURN_CLOCK_STEP_SECONDS` and the rest) are the server's, in `crates/server/src/config.rs`; these are presentation only and
// decide nothing (CLAUDE.md rule 7).

/** A second, in milliseconds: a unit, not configuration. */
export const MS_PER_SECOND = 1000;

/** R10197000: the player-turns in a round, one for each seat: what a step of the turn clock counts in. */
export const PLAYER_TURNS_PER_ROUND = 2;

/** Seconds in a minute: the unit the `m:ss` clocks divide by. */
export const SECONDS_PER_MINUTE = 60;

/** Digits a seconds field is padded to: "1:05". */
export const SECONDS_DIGITS = 2;

/**
 * R439: the final stretch of a turn clock. The readout rounds up (`formatClock`), so the stretch
 * starts exactly when it first reads "30s".
 */
export const TURN_CLOCK_FINAL_MS = 30 * MS_PER_SECOND;

/**
 * The margin before the final stretch where the readout already repaints at the fast pace, so the
 * first beat at 30 seconds is never late: the slow pace's repaint can land up to a second after the
 * stretch starts to count, and this leaves four seconds to spare.
 */
export const TURN_CLOCK_LEAD_MS = 5 * MS_PER_SECOND;

/** How often the readout repaints in the urgent stretch, its lead-in and while a prompt or an unanswered mulligan (R268) shows. */
export const CLOCK_FAST_TICK_MS = 200;

/** How often the readout repaints otherwise: its text changes once a second (`formatClock` rounds up). */
export const CLOCK_SLOW_TICK_MS = MS_PER_SECOND;

/**
 * How often `DeadlineAlarm` reads its deadline inside its warning, which draws nothing. Outside the
 * warning it reads at `CLOCK_SLOW_TICK_MS`: a 1 s cadence skips beats on an off-second deadline
 * (R439, R506), so only the beat-free stretch may tick slowly.
 */
export const DEADLINE_ALARM_TICK_MS = 250;

/** R439: the last stretch inside it, where the tick sharpens and the heartbeat quickens ("10s"). */
export const TURN_CLOCK_LAST_MS = 10 * MS_PER_SECOND;

/**
 * The fuse runs round the screen's four edges, clockwise from the top-left corner, and each edge is
 * an equal share of the burn whatever its length in pixels, so a corner is always a quarter.
 */
export const FUSE_EDGES = 4;

/** Percent of an edge: the unit the fuse's spark is placed in. */
export const PERCENT = 100;
