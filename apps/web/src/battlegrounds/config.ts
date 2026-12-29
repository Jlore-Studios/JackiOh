// Battlegrounds' own numbers of the client. The mode's are the pure crate's, read through `bgConstants()`
// (CLAUDE.md rule 9).

import { BG_ACTIONS_PER_SECOND } from "@jackioh/server-config";

import { MS_PER_SECOND } from "../game/clockConstants.ts";

/** The strengths the local game's bots take in turn, so a table is mixed. */
export const LOCAL_BOT_STRENGTHS = [2, 3, 4] as const;

/** How often the shop's clock is drawn again. */
export const CLOCK_TICK_MS = 1_000;

/** From this many seconds left the clock is drawn urgent. */
export const CLOCK_URGENT_SECONDS = 10;

/** A phase's deadline told again more than this much later is its clock started again (R9256002), not a slow answer. */
export const CLOCK_RESTART_MS = 3000;

/** The rounds whose shop draws the hints that a glow says as well; after them they are said to a screen reader alone. */
export const HINTED_ROUNDS = 1;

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

/** The least time between two turns to another player (R9939000): under the server's rate, whatever a finger does. */
export const WATCH_TURN_MS = (MS_PER_SECOND / BG_ACTIONS_PER_SECOND) * 1.5;

/** How often the local game plays a round of the bots on once the person is out. */
export const WATCH_ROUND_MS = 2500;

/** How long the read of an ended game waits for its next try, and how many tries it has. */
export const END_RETRY_MS = 3000;
export const END_READ_ATTEMPTS = 10;

/** From this many players left the music is the tenser one (R9953000). */
export const TENSE_ALIVE = 4;

/** The heroes Yours lists, best first (#9263). */
export const BEST_HEROES_SHOWN = 5;

/** The gap between a mark and the note that stands beside it. */
export const NOTE_GAP_PX = 8;

/**
 * #9950: how long each thing that happens in the shop is shown, in ms at the player's effects speed. All of it is drawn
 * over the table by copies that take no press, so none of it holds up a tap.
 */
export const SHOP_MOTION_MS = {
  /** One card of a new shop coming down, and the wait before the next one's. */
  deal: 260,
  dealStep: 45,
  /** What a refresh takes away. */
  clear: 180,
  /** A card to where it now stands: bought, played or moved. */
  carry: 280,
  /** A sold card into the tavern, and the coin it pays on its way out. */
  sell: 300,
  coin: 380,
  /** A spell cast, up off the table. */
  cast: 420,
  /** The tavern's new star. */
  star: 700,
  /** A Radiant copy: its copies gather, it shows itself, and it goes to the hand. */
  gather: 380,
  shine: 760,
  land: 320,
} as const;
