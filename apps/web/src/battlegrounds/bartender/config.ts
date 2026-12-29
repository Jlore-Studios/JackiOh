// When the bartender speaks, and how long they are heard and read (R9954001).

/** Between two of their remarks, but for those that will not wait: a result, a triple, a last warning. */
export const CHATTER_GAP_MS = 5000;
/** A card played this soon after the last is one of a run, and a run is let be. */
export const RUN_OF_PLAYS_MS = 1500;
/** How long a remark waits for a card to finish. */
export const CHATTER_WAIT_MS = 2500;
export const PRESSING_WAIT_MS = 5000;
/** A breath after the card, or after what happened. */
export const BREATH_MS = 250;

/** The chance of a word on each. What is not here is always worth one. */
export const REMARK_CHANCE = {
  /** A card with a line of its own, and one the bartender may only say something of. */
  named: 0.9,
  play: 0.6,
  /** The third of a kind in the backrow. */
  three: 0.9,
  sell: 0.2,
  freeze: 0.3,
  refresh: 0.7,
  tier: 0.85,
  /** As a round opens: on the fight just fought, or on nothing at all. */
  result: 0.75,
  chat: 0.5,
} as const;

/** The refresh of one round they remark on. */
export const MANY_REFRESHES = 4;
/** A run of fights won or lost worth a word, and again after as many more. */
export const STREAK_STEP = 3;
/** Attack and Health together, of a card as printed. */
export const BIG_STATS = 14;
export const SMALL_STATS = 3;
/** Of a hero's Health at the start. */
export const LOW_HEALTH_SHARE = 1 / 3;

/** The bubble stays this long after the last word, and never less than this in all. */
export const BUBBLE_TRAIL_MS = 900;
export const BUBBLE_MIN_MS = 2400;

/** What is heard of a line recorded nowhere: long enough to read it. */
export const UNRECORDED_MS = 2500;

/** Where the choice to quiet the bartender is kept on the device. */
export const QUIET_KEY = "jackioh.battlegrounds.bartender-quiet.v1";

/**
 * The longest a line may be, in English and in Chinese: what its bubble holds on the smallest phone without reaching a
 * card, a control or the clock (measured at 360 × 740, 390 × 844, 667 × 375 and 844 × 390).
 */
export const LINE_MAX_CHARS = [55, 24] as const;
