// Battlegrounds' own numbers of the client. The mode's are the pure crate's, read through `bgConstants()`
// (CLAUDE.md rule 9).

/** The strengths the local game's bots take in turn, so a table is mixed. */
export const LOCAL_BOT_STRENGTHS = [2, 3, 4] as const;

/** How often the shop's clock is drawn again. */
export const CLOCK_TICK_MS = 1_000;

/** From this many seconds left the clock is drawn urgent. */
export const CLOCK_URGENT_SECONDS = 10;

/** A phase's deadline told again more than this much later is its clock started again (R9256002), not a slow answer. */
export const CLOCK_RESTART_MS = 3000;

/** How long a Radiant copy that was just fused shows it. */
export const FUSED_SHOWN_MS = 2400;

/** What a fight leaves of its time for the damage to add up, and the most of a short time that may be (R9261000). */
export const COMBAT_SUM_MS = 4000;
export const COMBAT_SUM_SHARE = 0.25;

/** The pause after a step of the fight has settled, before the effects speed. */
export const COMBAT_GAP_MS = 450;

/** How long a step of the fight stays with no movement in it, before the effects speed. */
export const COMBAT_STILL_MS = 1100;

/** How long the damage is held after Skip, before the fight counts as seen. */
export const COMBAT_SEEN_MS = 3000;

/** How long after the server refused a seen fight for its rate it is told again: the second the rate is counted over. */
export const SEEN_AGAIN_MS = 1000;

/** How often the local game plays a round of the bots on once the person is out. */
export const WATCH_ROUND_MS = 2500;

/** How long the read of an ended game waits for its next try, and how many tries it has. */
export const END_RETRY_MS = 3000;
export const END_READ_ATTEMPTS = 10;

/** From this many players left the music is the tenser one (R9953000). */
export const TENSE_ALIVE = 4;

/** The heroes Yours lists, best first (#9263). */
export const BEST_HEROES_SHOWN = 5;
