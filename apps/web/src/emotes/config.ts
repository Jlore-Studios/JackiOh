// The emote client's numbers (rule 9). The SEND limits are the engine's (re-exported by
// `src/wire/emotes.ts`), because the server enforces them too (R643).

/** An emoji sticker's whole show: pop, bounce, hold and fade (issue §4, "2s total"). */
export const EMOTE_EMOJI_MS = 2000;

/** R10041003: the rays of light that burst behind a Legendary or Mythic sticker. */
export const CHASE_BURST_RAYS = 12;

/** A voice-line bubble's least span, whatever the line (issue §3). */
export const EMOTE_BUBBLE_MIN_MS = 2000;
/** …and never longer. */
export const EMOTE_BUBBLE_MAX_MS = 4000;

/** How often an open menu re-reads the limiter, so the wait counts down. */
export const EMOTE_MENU_TICK_MS = 1_000;

/** An open emote menu's least gap to the viewport's left and right edges (#219). */
export const EMOTE_MENU_EDGE_PX = 8;

/**
 * A `say` persona's rate is wpm; a SAPI persona's a percent of baseline, which SAPI documents at ~180.
 * Felinors' echo runs past the base voice (issue §3's mix); the bubble holds for it.
 */
export const SAPI_BASELINE_WPM = 180;
/** R5526000: a Kokoro persona's pace at speed 1, for a line the voice manifest gives no `ms`. */
export const KOKORO_BASELINE_WPM = 165;
export const FELINORS_ECHO_TAIL_MS = 120;

/** The portrait's squash and glint when its menu or inspect view opens (R1331). */
export const PORTRAIT_REACT_MS = 320;

/** How many motes drift over each portrait's oval (R1332). */
export const PORTRAIT_MOTE_COUNT = 6;
/** The motes drift in this many groups, one animated layer each (R5391000); mote i is in group i % this. */
export const PORTRAIT_MOTE_PHASES = 3;
/** One mote's drift, from rising in the oval's lower half to fading at its top. */
export const PORTRAIT_MOTE_DRIFT_MS = 6000;
/** One breath of a portrait's light, dim to bright. */
export const PORTRAIT_BREATH_MS = 4200;
/** A mote starts at least this many percent of the oval inside its edge, on each axis. */
export const PORTRAIT_MOTE_EDGE_PCT = 14;
/** The smallest mote, in percent of the oval's width. */
export const PORTRAIT_MOTE_MIN_PCT = 5;
export const PORTRAIT_MOTE_MAX_PCT = 10;

/** R10040002: one pass of a Legendary or Mythic hero's own movement. */
export const HERO_MOVE_MS = 2600;
/** R10040002: a Mythic hero's answer to a hit; a win's hop takes twice this. */
export const HERO_REACT_MS = 300;
/** R10040002: one breath of a Mythic hero's dressing. */
export const HERO_DRESSING_LOOP_MS = 3200;
/** R10040002: an entrance played in the Collection; on the board it lasts as long as the opening deal. */
export const HERO_ENTRANCE_PREVIEW_MS = 2400;
