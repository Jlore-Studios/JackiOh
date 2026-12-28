// Every number and key the player statistics state (rule 9; R639), the browser's own (§9.11, R376).

import type { MarkColor } from "../cards/marks.ts";

export const PLAYER_STATS_KEY = "jackioh.stats.v1";

export const PLAYER_STATS_VERSION = 1;

/** R8940000: the key and version of the logs of games not yet counted (`gameLogs.ts`). */
export const GAME_LOGS_KEY = "jackioh.gameLogs.v1";

export const GAME_LOGS_VERSION = 1;

/** R8940000: the logs kept at once, the least recently written dropped first; at least the daily games an account runs. */
export const GAME_LOGS_MAX = 40;

/** R639: the games logged before the fan deals from every set; until then Core (R374, R704). */
export const ROTATION_MIN_GAMES = 10;

/** R639: how long the fan holds a card before the next slot swaps, in ms. */
export const ROTATION_INTERVAL_MS = 7000;

/** R704: how long a swap takes, in ms; landing.tsx hands it to landing.css as `--fan-swap`. */
export const ROTATION_SWAP_MS = 1200;

/** R639: a card whose text fits unshrunk (`fit.ts`'s two shortest tiers) is drawn this many times as readily. */
export const FEATURE_WEIGHT_PLAIN = 4;

/** R639: the weight of a card whose text needs shrinking. */
export const FEATURE_WEIGHT_DENSE = 1;

/** R639: the longest length tier (`fit.ts`) that still counts as fitting unshrunk. */
export const FEATURE_PLAIN_MAX_TIER = "m";

/** R1017002: the draw weight of a hero portrait's full-art card while the Full-art cards setting is on. */
export const FULL_ART_WEIGHT_FACTOR = 2;

/** R1584000: how long the showcase shows one stat, in ms; everything one stat plays fits inside it. */
export const SHOWCASE_INTERVAL_MS = 6000;

/** R1584000: a stat's card coming in, and back after a death, in ms; landing.tsx hands it to landing.css as `--showcase-lead`. */
export const SHOWCASE_LEAD_MS = 1200;

/** R1584000: the card's wait after each animation, before the next or its rest, in ms. */
export const SHOWCASE_BEAT_GAP_MS = 900;

/** R1743000: a card's plays (games, times faced) before a per-play stat can name it, so one game does not win it. */
export const SHOWCASE_MIN_PLAYS = 5;

/** R2649000: the engine's `FROZEN_MARK` (`config.rs`, R1174000): `added: true` as a freeze lands, `false` as it thaws. */
export const FROZEN_MARK = "frozen";

/** R2649000: the engine's `FROZEN_MARK` color key (`config.rs`): the frost the stage's `freeze` and `thaw` draw. */
export const FROZEN_MARK_COLOR: MarkColor = "cyan";

/** R2649000: Classic #20 The Power to Punish's mark (R437), as the stage's `doom` draws it. */
export const DESTROY_MARK = "destroy";

/** R2649000: Classic #20's mark color: #50's aura, in red (R437). */
export const DESTROY_MARK_COLOR: MarkColor = "red";

/** R1583000: the games logged before the device names a Pocket Pick. */
export const POCKET_PICK_MIN_GAMES = 10;

/** R1583000: a card's plays logged before it can be the Pocket Pick, so one game does not win it. */
export const POCKET_PICK_MIN_PLAYS = 3;

/** R654: the games a card must appear in to show a win rate, not "not enough games". */
export const CARD_STATS_MIN_SAMPLE = 20;


/** R654: the players tab's search debounce, in ms. */
export const PLAYER_SEARCH_DEBOUNCE_MS = 300;

/** R1966000: decimal places of a set's win rates and change and of a card's standard errors. */
export const SET_STATS_DIGITS = 1;

/** R2895000: decimal places of each end of a card's Adjusted range. */
export const ADJUSTED_RANGE_DIGITS = 1;

/** R2895000: decimal places of each end of a card's Win rate range. */
export const WIN_RATE_RANGE_DIGITS = 0;

/** R4707002: decimal places of a rolled outcome's Expected and Share percents. */
export const ROLLED_SHARE_DIGITS = 1;

/** R1973002: the games a patch needs before its tab is offered; R3324000: the newest patch's always is, collecting its data. */
export const STATS_PATCH_MIN_GAMES = 1000;

/** R1973002: how many of the newest patches with enough games have a tab (R3324000). */
export const STATS_PATCHES_OFFERED = 5;

/** R5186000: how long a card statistics read waits before the page asks the server how its load is going, in ms. */
export const STATS_LOADING_AFTER_MS = 1500;

/** R5186000: how often the page asks again while the read waits, in ms. */
export const STATS_LOADING_POLL_MS = 1000;

/** R5186000, R5219000: the fullest the progress bar draws before the read answers, which it nears and never reaches. */
export const STATS_LOADING_SHARE_MAX = 0.99;

/** R5219000: how often the bar redraws on the page's own clock, in ms, so it never stands still. */
export const STATS_LOADING_TICK_MS = 200;

/** R5219000: the time to expect before the server has told one, in ms (no load has finished since it started). */
export const STATS_LOADING_GUESS_MS = 60_000;

/** R5481000: how often the chip redraws its age on the page's own clock, in ms. */
export const STATS_LAST_UPDATED_TICK_MS = 30_000;

/** R5481000: how long the chip waits after an ask that failed before it asks again, in ms. */
export const STATS_LAST_UPDATED_RETRY_MS = 30_000;

/** R5481000: answers with no load and no age (`STATS_LOADING_POLL_MS` apart) before the chip stops asking: a server with nothing stale never loads. */
export const STATS_LAST_UPDATED_IDLE_ASKS = 10;

/** R5219000: how much of `STATS_LOADING_SHARE_MAX` the bar has filled at the time to expect; it keeps creeping after. */
export const STATS_LOADING_SHARE_AT_EXPECTED = 0.75;

/** R9961000: the key and version of the device's count of finished Battlegrounds games (`battlegroundsTally.ts`). */
export const BATTLEGROUNDS_TALLY_KEY = "jackioh.battlegroundsTally.v1";

export const BATTLEGROUNDS_TALLY_VERSION = 1;

/** R9961000: the live games kept at once, not yet counted, the oldest dropped first. A person has one at a time. */
export const BATTLEGROUNDS_OPEN_GAMES_MAX = 10;

/** R9961000: how long the homescreen holds its hand for Battlegrounds' code and the server's answer, in ms. */
export const BATTLEGROUNDS_FAN_WAIT_MS = 4000;
