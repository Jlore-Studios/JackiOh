// Battlegrounds' own numbers of the client. The mode's are the pure crate's, read through `bgConstants()`
// (CLAUDE.md rule 9).

/** The strengths the local game's bots take in turn, so a table is mixed. */
export const LOCAL_BOT_STRENGTHS = [2, 3, 4] as const;

/** How often the shop's clock is drawn again. */
export const CLOCK_TICK_MS = 250;

/** From this many seconds left the clock is drawn urgent. */
export const CLOCK_URGENT_SECONDS = 10;

/** How long a Radiant copy that was just fused shows it. */
export const FUSED_SHOWN_MS = 2400;
