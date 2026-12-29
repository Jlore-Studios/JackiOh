// Every number the board's client layers state that has no module of its own (CLAUDE.md rule 9);
// the rules numbers are the engine's.

import { PHONE_SHEET_QUERY, over, upTo } from "../breakpoints.ts";

/**
 * R745: the most lines the game log draws for one viewer, its window's included; past it the
 * oldest drop off. Planning measured greedy-vs-greedy games of 9 to 31 turns at 118 to 580 lines.
 */
export const LOG_HISTORY_LIMIT = 1000;

/** #4614: how many rows past each edge of the log's viewport stay mounted, past the visible ones. */
export const LOG_OVERSCAN_ROWS = 10;

/** #4614: the height, in pixels, an unmeasured log row is assumed to be until it is measured. */
export const LOG_ROW_ESTIMATE_PX = 24;

/** #4614: how close, in pixels, to the log's bottom counts as pinned there when lines arrive. */
export const LOG_PIN_TOLERANCE_PX = 8;

/**
 * R1297000: how many particles a backdrop (`game/Backdrop.tsx`) draws: the most any field has, so
 * no backdrop grows past it and a still backdrop under reduced motion shows the same set.
 */
export const BACKDROP_PARTICLE_MAX = 18;

/** The share of the backdrop's width each particle steps to the right of the one before, in percent, wrapping at 100. */
export const BACKDROP_PARTICLE_X_STEP_PCT = 37;

/** The share of the backdrop's height each particle steps down from the one before, in percent, wrapping at 100. */
export const BACKDROP_PARTICLE_Y_STEP_PCT = 61;

/** How long after the one before each particle's motion starts, in milliseconds, so nothing moves in step. */
export const BACKDROP_PARTICLE_DELAY_STEP_MS = 430;

/**
 * R2388000: the result is written just after the view showing it, so once it has come a ranked
 * match's ranks read carrying no move yet is asked again: this many reads in all, this far apart.
 */
export const MATCH_RANKS_READ_ATTEMPTS = 5;
export const MATCH_RANKS_RETRY_MS = 1000;

/**
 * R9575000: how many more sockets a match page opens, on the reconnect backoff, after the server refuses it a
 * match its account still names and before it has shown a view: a match just paired may still be starting.
 */
export const MATCH_JOIN_RETRIES = 5;

/**
 * R336: a Conquest game's banner reads its series the same bounded way: a transport failure
 * or a malformed body is read again, this many reads in all, this far apart, then settles
 * silently. Only a well-formed `{ series: null }` latches "no series" at once.
 */
export const SERIES_BANNER_READ_ATTEMPTS = 5;
export const SERIES_BANNER_RETRY_MS = 1000;

/** #2645: board.css's two phone layouts, where the control bar keeps to one row. */
export const PHONE_BAR_QUERY = PHONE_SHEET_QUERY;

/** #2932: board.css's phone portrait block (`@media (max-width: 600px)`), where field cards keep a card shape and the match bar rides the top strip. */
export const PHONE_PORTRAIT_QUERY = upTo("phone");

/** R7329001: board.css's turn plate block, wherever the controls have a column of their own. */
export const TURN_PLATE_QUERY = `${over("narrow")} and ${over("short")}, (orientation: landscape) and ${upTo("short")}`;

/** #2877: the desktop layout's media query, where the hero tray shows the most chips. */
export const HERO_DESKTOP_QUERY = over("tablet");
/** #2877: the tablet layout's media query (761–1024px wide), between the phone and desktop layouts. */
export const HERO_TABLET_QUERY = `${over("narrow")} and ${upTo("tablet")}`;

/** #2877: how many entries the hero tray shows on a desktop layout before folding the rest behind `+N`. */
export const HERO_TRAY_DESKTOP_COUNT = 4;
/** #2877: how many entries the hero tray shows on a tablet layout before folding the rest behind `+N`. */
export const HERO_TRAY_TABLET_COUNT = 3;
/** #2877: how many entries the hero tray shows on a phone layout before folding the rest behind `+N`. */
export const HERO_TRAY_PHONE_COUNT = 2;

/** #3347: how long after the one before each card of the opening hand is dealt, in milliseconds (at Speed 1×). */
export const DEAL_STAGGER_MS = 140;

/** #3347: how long one dealt card takes to fly from its deck to its place in the hand, in milliseconds (at Speed 1×). */
export const DEAL_FLIGHT_MS = 320;

/** #3347: how long a deck's riffle plays, in milliseconds (at Speed 1×): the pile's top cards split and interleave once. */
export const RIFFLE_MS = 520;

/** #3347: how many leaves a deck's riffle draws, split between its two halves. */
export const RIFFLE_LEAVES = 6;

/** #3347: the least a hand card's place must have moved, in pixels, for the fan to spring it there instead of leaving it. */
export const HAND_SPRING_MIN_PX = 2;

/**
 * #8546: how long past a hand card's spring's own end handSpring.ts waits before it ends one still in flight. A browser that
 * draws frames has ended it by then, so the wait only ends a spring no frame moved, and never cuts one short.
 */
export const HAND_SPRING_GRACE_MS = 100;

/**
 * #3341: each board layout's card height, `clamp(minPx, (100cqh - fixedPx) / rows, maxPx)`: `fixedPx`
 * is what the layout spends on everything but cards (gaps, seats, controls, padding), `rows` how many
 * card heights it stacks (the field's four rows and the hand's share). Mirrored in `game/board.css`
 * (`--card-h`); `game/cardSizes.test.ts` holds the two together. The desktop also keeps ten hand
 * cards side by side (B30): `(100cqw - widthFixedPx) / widthRows`, the width the 250px sidebar,
 * the column gap and nine `--gap`s leave. `base` is the one-column board of 601–760px, `tablet` the
 * upright tablet, `practiceTablet` the same in a practice game (the control bar keeps its status row and turn note's
 * line, 74px more than `fixedPx`, #7906), `phone` the portrait phone, `phoneReplay` the same in a replay, whose
 * control bar is one 44px row at the top with no End turn (R9625000), and `landscape` the phone on its side. The
 * opponent's hand, face up at the end (R434), keeps the backs' row: no layout re-budgets for it.
 */
export const BOARD_CARD_BUDGET = {
  desktop: { minPx: 56, fixedPx: 203, rows: 5.48, maxPx: 119, widthFixedPx: 316, widthRows: 10.66 },
  tablet: { minPx: 60, fixedPx: 355, rows: 5.3, maxPx: 113 },
  practiceTablet: { minPx: 60, fixedPx: 429, rows: 5.3, maxPx: 113 },
  base: { minPx: 60, fixedPx: 330, rows: 5.88, maxPx: 112 },
  phone: { minPx: 44, fixedPx: 330, rows: 5.24, maxPx: 94 },
  phoneReplay: { minPx: 44, fixedPx: 302, rows: 5.24, maxPx: 94 },
  landscape: { minPx: 40, fixedPx: 28, rows: 4.73, maxPx: 72 },
} as const;

/**
 * #3341: how much bigger a lifted hand card is drawn than at rest, per layout (`--hand-lift-scale`
 * in `game/board.css`; `game/cardSizes.test.ts` holds the two together).
 */
export const HAND_LIFT_SCALE = { desktop: 1.22, tablet: 1.14, phone: 1.9, landscape: 1.7 } as const;

/**
 * #3341: the share of the hand card's height a lifted card rises (`--hand-lift-rise` in
 * `game/board.css`). The phone on its side has no height to spare, so its lift stays put.
 */
export const HAND_LIFT_RISE = { desktop: 0.1, tablet: 0.12, phone: 0.4 } as const;

/**
 * R10185000: a drawn card's reveal (DrawReveal.tsx) at speed 1, in three legs: out of the deck, turning face up and
 * growing; held to be read; and home into the hand. The effects speed divides each (R201). The `drawn` row stays
 * 250 ms, so the reveal plays on over the next moments of play and holds nothing back.
 */
export const DRAW_REVEAL_OUT_MS = 300;
export const DRAW_REVEAL_HOLD_MS = 300;
export const DRAW_REVEAL_HOME_MS = 300;

/** R10185000: the share of a revealed card's width each card in flight stands over from the one before, so each shows. */
export const DRAW_REVEAL_FAN_SHARE = 0.62;

/** R10185000: the room kept, in pixels, between a revealed card and the control column or the hand it stands beside. */
export const DRAW_REVEAL_GAP_PX = 12;
