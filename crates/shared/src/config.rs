//! The shared logic's numbers (CLAUDE.md rule 9): the server re-exports the ones it or `serverConfig.ts`
//! names, and hosts of `jackioh-wasm-core` read them from its `constants` export; none restates one.

use jackioh_engine::EmoteId;
use jackioh_engine::wire::KeywordKind;
use jackioh_engine::wire::PrintedRarity;
use serde::{Deserialize, Serialize};

use crate::cosmetics::CosmeticRarity;

/// Milliseconds in a second: rows and clocks are in epoch ms; the series' pick clock is in seconds.
pub const MS_PER_SECOND: i64 = 1000;
/// Milliseconds in a minute, from [`MS_PER_SECOND`]: rate-limiter windows and sweeps count in it.
pub const MS_PER_MINUTE: i64 = 60 * MS_PER_SECOND;

/// SPEC §11 R330: game wins that take a Conquest series, one per deck of a trio (a won deck is locked).
/// `tests/series.rs` asserts it equals the validator's `TRIO_DECKS`.
pub const SERIES_WINS_NEEDED: i32 = 3;
/// SPEC §11 R334: the most games a series plays, draws included: room for two draws past the fifth game
/// (2 × `SERIES_WINS_NEEDED` − 1). At the cap more wins takes the series; equal wins is a draw.
pub const SERIES_MAX_GAMES: i32 = 7;
/// SPEC §11 R333: how long both players have to pick their deck for the next series game.
pub const SERIES_PICK_SECONDS: i64 = 60;

/// R5865904: how many times as much a Radiant Second Jolt (VG #62.1) deals and heals as the numbers stamped on
/// it (R5865303). It restates `RADIANT_TIMES` in `c062_1_second_jolt.rs`, which the shared face model cannot
/// read (the cards crate takes none of this one); `tests/face.rs` pins the two together
/// (`r5865303_a_radiant_second_jolt_deals_and_heals_what_its_face_words`).
pub const SECOND_JOLT_RADIANT_TIMES: i32 = 2;

/// R637, R2179001: the Temporary count at which a hand card is discarded at its owner's next end of turn;
/// the face model's badge counts above it (`face/state.rs`).
pub const TEMPORARY_LAST_COUNT: i32 = 1;

/// R5375000: a frame printing at least this many tag chips prints each short (`tag_short` in
/// `face/model.rs`, "Hmn" for Human).
pub const TAG_SHORT_FROM_CHIPS: usize = 2;
/// R5375000: the most characters of a tag's short form, so [`TAG_ROW_MOST_CHIPS`] fit the row.
pub const TAG_SHORT_MAX_CHARS: usize = 4;
/// R5375000: the most tag chips the row holds short, the most a catalog card prints (Stinkyscape+
/// #4 Profe Yates' four); a card printing more needs its face checked.
pub const TAG_ROW_MOST_CHIPS: usize = 4;

/// Glitch (issue #170, SPEC §7, `face/glitch.rs`): the fixed seed every host jumbles with, so all clients
/// print the same jumble.
pub const GLITCH_SEED: u32 = 170;
/// Out of [`GLITCH_ODDS_SCALE`]: below this a Glitch character becomes a glyph.
pub const GLITCH_SWAP_IN: u32 = 45;
/// Out of [`GLITCH_ODDS_SCALE`]: below `GLITCH_SWAP_IN` plus this it gains a combining mark.
pub const GLITCH_MARK_IN: u32 = 35;
pub const GLITCH_ODDS_SCALE: u32 = 100;

// The match host's numbers: clocks (SPEC §9.5, R79, R268, R744), relays (R738) and the rematch
// window (R672, R2685000) that `host` decides with; the server re-exports them.

/// R79, R10197000: the active player's turn clock, climbing by turn number through these steps.
pub const TURN_CLOCK_STEP_SECONDS: [i64; 4] = [45, 60, 75, 90];
/// R10197000: rounds (a player-turn each) per step.
pub const TURN_CLOCK_ROUNDS_PER_STEP: i32 = 2;
/// R79: a prompt held by the non-active player (e.g. a trap on the opponent's turn).
pub const PROMPT_CLOCK_SECONDS: i64 = 30;
/// SPEC §11 R268: the mulligan clock: one deadline for both seats (open at once, R265), armed when the
/// window opens and never re-armed; on expiry every seat still owing times out and keeps its hand.
pub const MULLIGAN_CLOCK_SECONDS: i64 = 45;
/// R79: grace after a disconnect before `disconnectExpired` ends the match as a loss.
pub const DISCONNECT_GRACE_SECONDS: i64 = 60;
/// R79, R389: hard wall-clock ceiling; reaching it ends the match as a draw via `ceilingReached`. Doubled
/// with v0.2.0's 60-player-turn cap (75 minutes at a full clock).
pub const MATCH_CEILING_MINUTES: i64 = 120;
/// SPEC §11 R776000: how long a clock's server action whose log row the store failed to write waits
/// before running out again (retried at this pace, never in a loop).
pub const MATCH_SERVER_ACTION_RETRY_MS: i64 = 1_000;
/// R1452: how long a bot waits to decide again when its move could not be logged (never a loop).
pub const BOT_WRITE_RETRY_MS: i64 = 1_000;
/// SPEC §11 R7859003: the least time between two accepted actions of a seat a bot token drives, while the
/// other seat is a person. With no person in the match there is no gap.
pub const BOT_MIN_ACTION_GAP_MS: i64 = 1_000;
// SPEC §9.14, Conduct (#7860): a bot token's standing, #7857's numbers where it names one. Shares are per
// mille (R7860002); a hard limit is the most allowed (R7860009).
/// R7860011: the newest games since the token's standing began that one judgement reads.
pub const BOT_CONDUCT_WINDOW_GAMES: usize = 50;
/// R7860011: below this many games in the window no soft signal is judged; the hard limits still are.
pub const BOT_CONDUCT_MIN_GAMES: usize = 10;
/// R7860008: the least games against a person before the objection share is judged.
pub const BOT_CONDUCT_MIN_PERSON_GAMES: usize = 10;
/// R7860014: games since a throttle, none breaching, that lift it.
pub const BOT_THROTTLE_CLEAN_GAMES: usize = 10;
/// R7860012: shares breached at once that suspend a token.
pub const BOT_BREACHES_TO_SUSPEND: usize = 2;
/// R7860015: the strike that disables a token for review.
pub const BOT_STRIKES_TO_REVIEW: u32 = 3;
/// R7860013: the first suspension's length, doubled for each strike after the first. At least an hour, so
/// an hour's hard limit (R7860010) never judges the hour a suspension lapses in.
pub const BOT_SUSPENSION_BASE_MS: i64 = 24 * 60 * MS_PER_MINUTE;
/// R7860017: the arena games a throttled token may start in the last hour.
pub const BOT_THROTTLED_GAMES_PER_HOUR: u32 = 6;
/// A conduct hour, in ms: the hour counts' bucket and the throttle's look-back.
pub const BOT_CONDUCT_HOUR_MS: i64 = 60 * MS_PER_MINUTE;
/// R7860007: a concede before this turn counts as an early concede.
pub const BOT_EARLY_CONCEDE_TURN: u32 = 4;
/// R7860002: a share's watch level, per mille of its breach level.
pub const BOT_WATCH_OF_LIMIT_PERMILLE: u32 = 750;
const fn bot_conduct_watch(breach: u32) -> u32 {
    breach * BOT_WATCH_OF_LIMIT_PERMILLE / 1000
}
/// R7860002.
pub const BOT_REFUSED_BREACH_PERMILLE: u32 = 100;
pub const BOT_REFUSED_WATCH_PERMILLE: u32 = bot_conduct_watch(BOT_REFUSED_BREACH_PERMILLE);
/// R7860003.
pub const BOT_TOO_FAST_BREACH_PERMILLE: u32 = 150;
pub const BOT_TOO_FAST_WATCH_PERMILLE: u32 = bot_conduct_watch(BOT_TOO_FAST_BREACH_PERMILLE);
/// R7860004.
pub const BOT_CLOCK_TURNS_BREACH_PERMILLE: u32 = 250;
pub const BOT_CLOCK_TURNS_WATCH_PERMILLE: u32 = bot_conduct_watch(BOT_CLOCK_TURNS_BREACH_PERMILLE);
/// R7860005.
pub const BOT_IDLE_TURNS_BREACH_PERMILLE: u32 = 600;
pub const BOT_IDLE_TURNS_WATCH_PERMILLE: u32 = bot_conduct_watch(BOT_IDLE_TURNS_BREACH_PERMILLE);
/// R7860006.
pub const BOT_ABANDON_BREACH_PERMILLE: u32 = 200;
pub const BOT_ABANDON_WATCH_PERMILLE: u32 = bot_conduct_watch(BOT_ABANDON_BREACH_PERMILLE);
/// R7860007.
pub const BOT_EARLY_CONCEDE_BREACH_PERMILLE: u32 = 200;
pub const BOT_EARLY_CONCEDE_WATCH_PERMILLE: u32 = bot_conduct_watch(BOT_EARLY_CONCEDE_BREACH_PERMILLE);
/// R7860008.
pub const BOT_OBJECTION_BREACH_PERMILLE: u32 = 150;
pub const BOT_OBJECTION_WATCH_PERMILLE: u32 = bot_conduct_watch(BOT_OBJECTION_BREACH_PERMILLE);
/// R7860009: the most reducer refusals one game may hold.
pub const BOT_GAME_REFUSED_MAX: u32 = 50;
/// R7860009: the most refusals for going too fast one game may hold.
pub const BOT_GAME_TOO_FAST_MAX: u32 = 50;
/// R7860009: the most malformed frames one game may hold.
pub const BOT_GAME_MALFORMED_MAX: u32 = 20;
/// R7860010: the most refused requests and upgrades in one hour.
pub const BOT_HOUR_REFUSALS_MAX: u32 = 200;
/// R7860010: the most queue joins left in one hour.
pub const BOT_HOUR_QUEUE_CHURN_MAX: u32 = 60;
// SPEC §9.14, The qualifier and The Bot Arena (#7861): `bot_arena`'s numbers.
/// R7861001: the qualifier wins that qualify a token.
pub const BOT_QUALIFY_MIN_WINS: u32 = 3;
/// R7861001: the qualifier games the bar reads.
pub const BOT_QUALIFY_GAMES: usize = 10;
/// R7861003: the strength (`BOT_STRENGTHS`' index, weakest first) a qualifier's house bot plays at.
pub const BOT_QUALIFY_STRENGTH: usize = 0;
/// R7861005: how long an arena ticket waits before a house bot fills the seat.
pub const BOT_ARENA_WAIT_MS: i64 = 30_000;
/// R7861005: the widest arena rating gap two tokens are paired across.
pub const BOT_ARENA_PAIR_GAP: f64 = 300.0;
/// R7861006: the most qualifier and arena games one account holds at once.
pub const BOT_ARENA_CONCURRENT_MAX: u32 = 3;
/// R7861006: the most qualifier and arena games one account starts in a UTC day.
pub const BOT_ARENA_GAMES_PER_DAY: u32 = 200;
/// R7861007: the deviation of a house bot's fixed arena rating (its strength's seed rating).
pub const BOT_ARENA_HOUSE_DEVIATION: f64 = 50.0;
/// R7861009: the most tokens the public arena leaderboard lists.
pub const ARENA_LEADERBOARD_SIZE: usize = 100;
/// A UTC day, in ms, as `BOT_ARENA_GAMES_PER_DAY` counts it.
pub const BOT_ARENA_DAY_MS: i64 = 24 * 60 * MS_PER_MINUTE;
// SPEC §9.14, Meeting people and Ranked (#7862): `bot_people`'s numbers.
/// R7862000: the arena games a token has played before it may meet a person.
pub const BOT_HUMAN_QUEUE_MIN_ARENA_GAMES: u32 = 20;
/// R7862000: the arena rating a token holds before it may meet a person: the rating every token starts the
/// arena at (`RATING_START`), so a token that has lost more than it won against the arena's field stays there.
pub const BOT_HUMAN_QUEUE_MIN_RATING: f64 = RATING_START;
/// R7864001: the reference bot's most actions in one turn.
pub const BOT_PLAY_TURN_ACTIONS_MAX: u32 = 40;
/// R7864001: its wait after a bare 429 or on a standing that admits no game.
pub const BOT_PLAY_RETRY_MS: i64 = 30 * MS_PER_SECOND;
/// R7864001: its least gap between two actions.
pub const BOT_PLAY_ACTION_GAP_MS: i64 = MS_PER_SECOND / 4;
/// R7864001: how often it polls its arena ticket.
pub const BOT_PLAY_POLL_MS: i64 = 2 * MS_PER_SECOND;
/// R7864001: its waits between attempts, the last repeating.
pub const BOT_PLAY_RECONNECT_DELAYS_MS: &[i64] = &[250, 500, 1_000, 2_000, 5_000];
/// R7864001: the closes it never reconnects after.
pub const BOT_PLAY_FINAL_CLOSES: &[u16] = &[4401, 4403, 4404, 4410, 4411, 4412];

/// SPEC §11 R738: the least time between two `aim` frames relayed for one seat. Faster aims are
/// coalesced, never queued: the newest waits out the interval and goes alone, so the opponent's arrow ends
/// where the sender's did. Bounds a scripted client. R2739001's `choiceHover` relays are coalesced per
/// seat by the same interval, on a window of their own.
pub const AIM_RELAY_INTERVAL_MS: i64 = 100;
/// SPEC §11 R672: how long one seat's rematch offer stands after a non-series match ends, so a stale
/// offer cannot summon a game after both moved on.
pub const REMATCH_OFFER_TTL_MS: i64 = 600_000;
/// R672: a normal rematch moves the rating once.
pub const STAKE_NORMAL: i32 = 1;
/// R672: a double-or-nothing rematch moves it twice. Ranked matches only.
pub const STAKE_DOUBLE: i32 = 2;

// The hidden rating: Glicko-2 (SPEC §9.12, R603), maths in `src/ranked/glicko2.rs`.

/// SPEC §11 R603: the rating a new profile starts at. Glicko-2 depends only on rating differences, so
/// R79's Elo ratings carry over; only deviation and volatility are new (migration 0022).
pub const RATING_START: f64 = 1000.0;
/// R603: a new profile's rating deviation: Glickman's start, the most uncertain rating.
pub const RATING_DEVIATION_START: f64 = 350.0;
/// R603: a new profile's rating volatility: Glickman's starting value.
pub const RATING_VOLATILITY_START: f64 = 0.06;
/// R603: Glicko-2's system constant τ, bounding how fast volatility moves (Glickman: 0.3–1.2).
pub const GLICKO_TAU: f64 = 0.5;
/// R603: displayed rating to Glicko-2 internal scale, 400 / ln 10 (Glickman's 173.7178; TS
/// `400 / Math.LN10`).
pub const GLICKO_SCALE: f64 = 400.0 / std::f64::consts::LN_10;
/// R603: the volatility iteration stops once its bracket is narrower than this (Glickman's ε).
pub const GLICKO_CONVERGENCE: f64 = 0.000001;
/// R603: the most volatility iterations one update runs; the cap only ends a non-finite input.
pub const GLICKO_MAX_ITERATIONS: u32 = 100;

// The visible ladder (SPEC §9.12, R605–R608), rules in `src/ranked/ladder.rs`. PUBLIC: the client reads
// divisions, pips and placements to draw a rank.

/// The shape of `RANK_TIER_PERCENTS` (SURFACE §4.2): serializes as TS's object, keys in TS order.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct RankTierPercents {
    pub rotten: i32,
    pub normal: i32,
    pub large: i32,
    pub golden: i32,
    pub mythic: i32,
}

/// SPEC §11 R606: the share of active players each Grape tier holds, in whole percents (sum 100), lowest
/// first: Rotten 12, Normal 60, Large 20, Golden 7, Mythic 1. A hidden rating's percentile among the
/// season's placed players is read off these.
pub const RANK_TIER_PERCENTS: RankTierPercents = RankTierPercents {
    rotten: 12,
    normal: 60,
    large: 20,
    golden: 7,
    mythic: 1,
};
/// R605: divisions per Grape tier, III up to I.
pub const RANK_DIVISIONS_PER_TIER: i32 = 3;
/// R605: pips per division, climbed one at a time; a full division promotes.
pub const RANK_PIPS_PER_DIVISION: i32 = 3;
/// R605: rated games a season's placements take; until played the player is a Raisin.
pub const RANK_PLACEMENT_GAMES: i32 = 5;
/// R606: pips a win gives before any bonus.
pub const RANK_WIN_PIPS: i32 = 1;
/// R606: pips a loss takes before any adjustment. A draw moves no pip.
pub const RANK_LOSS_PIPS: i32 = 1;
/// R606: the win that makes a streak this long, and every win after it, earns the streak bonus.
pub const RANK_STREAK_LENGTH: i32 = 3;
/// R606: the streak bonus, in pips, earned below Mythic Grape only.
pub const RANK_STREAK_BONUS_PIPS: i32 = 1;
/// R606: how far, in pips, the rank the hidden rating calls for must sit from the visible rank before a
/// game's pips lean toward it (one division).
pub const RANK_CONVERGENCE_GAP_PIPS: i32 = 3;
/// R606: pips the lean adds, to a win when the rating is above the visible rank, to a loss when below;
/// never fewer than a plain win or loss gives.
pub const RANK_CONVERGENCE_PIPS: i32 = 1;
/// R608: Jlorious is the top this-many Mythic Grape players by hidden rating.
pub const JLORIOUS_SIZE: usize = 100;

// Seasons (SPEC §9.12, R609). The reset is `src/ranked/season.rs`.

/// SPEC §11 R609: how far a season's soft reset pulls ratings toward the mean: 0 keeps them, 1 flattens.
pub const SEASON_RESET_STRENGTH: f64 = 0.5;
/// R609: the deviation a season's reset adds, in quadrature: `min(√(RD² + this²), RATING_DEVIATION_START)`.
pub const SEASON_RESET_DEVIATION_BOOST: f64 = 150.0;

/// R1560000: the deviation each AI promotion adds to a ladder bot's rating before its next rated game, in
/// quadrature as `SEASON_RESET_DEVIATION_BOOST`: `min(√(RD² + n × this²), RATING_DEVIATION_START)` for n
/// promotions since last rated; about one promotion's gain over its parent (35 to 241 Elo).
pub const BOT_PROMOTION_DEVIATION_BOOST: f64 = 150.0;

// The leaderboard's sort key (`src/ranked/board.rs`): one integer per rating record, sortable by a
// store as it is; it fits 53 bits, so a Luau number holds it exactly.

/// A placed Grape player's key is this plus their ladder position, above an unplaced player's 0.
pub const SORT_KEY_GRAPE_BASE: i64 = 1;
/// A Jlorious player's key is this plus their rating in fixed point: above every Grape key, below 2^51.
pub const SORT_KEY_JLORIOUS_BASE: i64 = 1 << 50;
/// The fractional bits of the rating inside a Jlorious key. A rating holds 14 whole bits, so one of 16384
/// or more (a hand-set rating stops at `DEV_RATING_MAX`, 3000) shares the top key, one below 0 the bottom.
pub const SORT_KEY_RATING_BITS: u32 = 36;

/// Milliseconds in a UTC day (an epoch-ms timestamp has no leap seconds).
pub const MS_PER_DAY: i64 = 86_400_000;

/// SPEC §11 R640001: the widest the rating window gets, in rating points; past it the empty-queue
/// fallback (R1453) seats a bot.
pub const MAX_FAIR_GAP: i64 = 400;

/// SPEC §11 R654: minimum games for a card row to show a win-rate percentage; below it the row says
/// "not enough games" and has no tier (R3022000). `GET /api/stats/cards` sends no played or drawn delta
/// (R3185000).
pub const CARD_STATS_MIN_SAMPLE: i64 = 20;

/// R1442: one bucket's log-normal fit of human think times: `ln(think_ms)` has mean `mu` and deviation
/// `sigma` over `samples` moves of `action_kind` (an `ActionType` literal), first or later in the turn, by
/// players in `rank_bucket` (a `RankTier` literal; `None` if no tier was read). R639000: `ln_legal_mean`
/// is the mean of `ln(legal_count)` over those moves, from which `THINK_COMPLEXITY_SLOPE` is measured.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct ThinkTimeFit {
    pub rank_bucket: Option<&'static str>,
    pub action_kind: &'static str,
    pub first_in_turn: bool,
    pub samples: usize,
    pub mu: f64,
    pub sigma: f64,
    pub ln_legal_mean: f64,
}

/// R1442: the think-time fits, pasted from `jackioh-server timing-fit` (CLAUDE.md rule 9) and read by the
/// ladder bots. Empty until enough human games are recorded.
pub const THINK_TIME_FITS: &[ThinkTimeFit] = &[];

/// R639000: one fitted number: `value`, over `samples` observations.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct ScalarFit {
    pub samples: usize,
    pub value: f64,
}

/// R639000: how people concede. `share` of losing players concede at all, never before turn `min_turn`,
/// once `deficit` behind (the AI's evaluation from their side, negated, R1442; normal with mean
/// `deficit_mu`, deviation `deficit_sigma`) and only while trailing (`Standing.behind`). The deficit
/// counts the enemy hero's health, so an even opening reads about 30 behind. `samples`: concessions fitted.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct ConcedeFit {
    pub samples: usize,
    pub share: f64,
    pub min_turn: i32,
    pub deficit_mu: f64,
    pub deficit_sigma: f64,
}

/// R639000: how people answer a draw offer: `accept_share` of `samples` seats offered one accepted.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct DrawAnswerFit {
    pub samples: usize,
    pub accept_share: f64,
}

/// R639000: how often a person's clock runs out: `chance_per_turn` of `samples` own turns.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct TimeoutFit {
    pub samples: usize,
    pub chance_per_turn: f64,
}

/// R639000: how people answer the end of a rematchable game (R672), over `samples` seats: `offer_share`
/// offer a rematch the opponent never meets, `accept_share` meet one offered first.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct RematchFit {
    pub samples: usize,
    pub offer_share: f64,
    pub accept_share: f64,
}

/// R639000, R645: the window an emote's delay is drawn from uniformly, in ms, over `samples` emotes.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
pub struct EmoteDelayFit {
    pub samples: usize,
    pub min_ms: f64,
    pub max_ms: f64,
}

/// R639000, R645: the share of bots dealt each persona, in `PERSONA_NAMES` order, over `samples` seats.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct PersonaWeights {
    pub samples: usize,
    pub weights: [f64; 4],
}

/// R639000: how much longer a think time grows per unit of `ln(legal_count)` above `ln_legal_mean`.
pub const THINK_COMPLEXITY_SLOPE: ScalarFit = ScalarFit {
    samples: 0,
    value: 0.2,
};

/// R639000: how much longer the moves of a winning turn take, in `ln(think_ms)`.
pub const THINK_LETHAL_SHIFT: ScalarFit = ScalarFit {
    samples: 0,
    value: 0.4,
};

/// R639000: the concession model a ladder bot draws its temper from; the prior's threshold sits about 40
/// past an even opening's deficit. R2660000: a bot reads only `share` and concedes only facing a lethal it
/// cannot stop (`jackioh_ai::unstoppable_lethal`); `min_turn` and the deficit stay fitted, unread.
pub const BOT_CONCEDE_FIT: ConcedeFit = ConcedeFit {
    samples: 0,
    share: 0.4,
    min_turn: 6,
    deficit_mu: 70.0,
    deficit_sigma: 20.0,
};

/// R639000: how often a ladder bot that stands behind accepts a draw offer.
pub const BOT_DRAW_ANSWER_FIT: DrawAnswerFit = DrawAnswerFit {
    samples: 0,
    accept_share: 0.25,
};

/// R2660001: when a ladder bot offers a draw: at the start of its turn, trailing by at least `min_behind`
/// (the scale of `Standing.behind`, about a point per point of hero health or unit stats), with chance
/// `chance_per_turn`. Hand-set: `timing-fit` fits no offer rate.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct DrawOfferRule {
    pub chance_per_turn: f64,
    pub min_behind: f64,
}

/// R2660001: a ladder bot offers a draw on one turn start in twenty while trailing by ten points or more.
pub const BOT_DRAW_OFFER: DrawOfferRule = DrawOfferRule {
    chance_per_turn: 0.05,
    min_behind: 10.0,
};

/// R639000: how often a ladder bot lets its turn clock run out.
pub const BOT_TIMEOUT_FIT: TimeoutFit = TimeoutFit {
    samples: 0,
    chance_per_turn: 0.01,
};

/// R639000: how often a ladder bot offers a rematch, and meets one.
pub const BOT_REMATCH_FIT: RematchFit = RematchFit {
    samples: 0,
    offer_share: 0.15,
    accept_share: 0.35,
};

/// R639000, R645: the window a ladder bot's triggered emote waits inside, after its trigger.
pub const BOT_EMOTE_DELAY_FIT: EmoteDelayFit = EmoteDelayFit {
    samples: 0,
    min_ms: 800.0,
    max_ms: 2500.0,
};

/// R639000, R645: the window a ladder bot's reply to a person's emote waits inside.
pub const BOT_EMOTE_REPLY_DELAY_FIT: EmoteDelayFit = EmoteDelayFit {
    samples: 0,
    min_ms: 800.0,
    max_ms: 2500.0,
};

/// R639000, R645: the weights a new ladder bot's persona is dealt by.
pub const BOT_PERSONA_WEIGHTS: PersonaWeights = PersonaWeights {
    samples: 0,
    weights: [0.4, 0.25, 0.2, 0.15],
};

/// R1452, R747000: one strength a ladder bot plays at: the AI's search budget, its style (`AiStyle`:
/// softmax temperature over the finalists in evaluation points, chance of passing over a found lethal), its
/// skill (the chance each decision follows that AI, else the skill miss, R2214000) and the rating its
/// `bot_ratings` row is seeded with (R610), what `expected_elo_for_skill` measured (`BOT_SEED_RATINGS`,
/// R748000). Always on the spec's resources, never a practice handicap (R180). The pass-over chance is
/// rolled at each lethal-finding decision and the bot decides again after every move, so it misses a lethal
/// for a whole turn less often than the chance says; calibration (R610) takes that in.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct BotStrength {
    pub budget: jackioh_ai::SearchBudget,
    pub temperature: f64,
    pub missed_lethal_chance: f64,
    pub skill: f64,
    pub seed_rating: f64,
}

/// R748000, R747000, R1454: the rating each strength seeds a new bot with, weakest first: the Elo column of
/// `SKILL_ELO_TABLE`, read in `const` so no number is stated twice (`expected_elo_for_skill`'s test holds
/// them equal). `jackioh-server bot-calibrate` measures the five strengths as built (budget, temperature,
/// miss chance and skill together, which the arena's curve does not) against each other, and `--write`
/// rewrites the table rows. A new bot takes `BOT_STRENGTHS[i]`'s; a bot already
/// in the pool keeps the R610 rating it earned. Rows: generation 14's calibration with the skill miss
/// (R2214000).
pub const BOT_SEED_RATINGS: [f64; SKILL_ELO_TABLE.len()] = seed_ratings_from_curve();

/// R748000: `SKILL_ELO_TABLE`'s Elo column, which `BOT_SEED_RATINGS` is.
const fn seed_ratings_from_curve() -> [f64; SKILL_ELO_TABLE.len()] {
    let mut seeds = [0.0; SKILL_ELO_TABLE.len()];
    let mut index = 0;
    while index < seeds.len() {
        seeds[index] = SKILL_ELO_TABLE[index].1;
        index += 1;
    }
    seeds
}

/// R2575000: the search budget of `BOT_STRENGTHS[2]` and `[3]`: the practice AI's `AI_BUDGET` before #2575
/// doubled it, kept so `BOT_SEED_RATINGS` (R748000) hold. Raising it is a person's call, then recalibrate.
pub const BOT_MID_STRENGTH_BUDGET: jackioh_ai::SearchBudget = jackioh_ai::SearchBudget {
    nodes: 600,
    lethal_nodes: 150,
    determinizations: 3,
    beam_width: 4,
    root_branching: 20,
    branching: 6,
    max_depth: 8,
    finalists: 3,
};

/// R1454, R1452: the strengths a new bot is drawn from, weakest first. A bot keeps its index
/// (`bots.strength`), so a change here changes every bot of that index.
pub const BOT_STRENGTHS: &[BotStrength] = &[
    BotStrength {
        budget: jackioh_ai::SearchBudget {
            nodes: 150,
            lethal_nodes: 40,
            determinizations: 1,
            beam_width: 2,
            root_branching: 10,
            branching: 4,
            max_depth: 6,
            finalists: 3,
        },
        temperature: 3.0,
        missed_lethal_chance: 0.4,
        skill: 0.0,
        seed_rating: BOT_SEED_RATINGS[0],
    },
    BotStrength {
        budget: jackioh_ai::SearchBudget {
            nodes: 300,
            lethal_nodes: 80,
            determinizations: 2,
            beam_width: 3,
            root_branching: 14,
            branching: 5,
            max_depth: 7,
            finalists: 3,
        },
        temperature: 2.0,
        missed_lethal_chance: 0.25,
        skill: 0.25,
        seed_rating: BOT_SEED_RATINGS[1],
    },
    BotStrength {
        budget: BOT_MID_STRENGTH_BUDGET,
        temperature: 1.0,
        missed_lethal_chance: 0.12,
        skill: 0.5,
        seed_rating: BOT_SEED_RATINGS[2],
    },
    BotStrength {
        budget: BOT_MID_STRENGTH_BUDGET,
        temperature: 0.4,
        missed_lethal_chance: 0.05,
        skill: 0.75,
        seed_rating: BOT_SEED_RATINGS[3],
    },
    BotStrength {
        budget: jackioh_ai::SearchBudget {
            nodes: 1200,
            lethal_nodes: 300,
            determinizations: 4,
            beam_width: 5,
            root_branching: 24,
            branching: 7,
            max_depth: 9,
            finalists: 4,
        },
        temperature: 0.0,
        missed_lethal_chance: 0.0,
        skill: 1.0,
        seed_rating: BOT_SEED_RATINGS[4],
    },
];

/// R748000: the AI generation (`crates/ai/generation.json`) `BOT_SEED_RATINGS` were measured on;
/// `bot-calibrate` shifts its anchor by the promotions after it.
pub const BOT_CALIBRATION_GENERATION: i64 = 14;

/// R747000, R748000: the Elo the reference (this build's AI at full skill) is held at in `SKILL_ELO_TABLE`,
/// and the strongest bot's seed (1200 from R1454 until generation 13's calibration added the promotions'
/// Elo, docs/bot-calibration.md); `bot-calibrate --write` rewrites it. Not `RATING_START`: pairing seats no
/// bot for a player rated above every bot (R1453).
pub const SKILL_ELO_ANCHOR: f64 = 1832.0;

/// R747000: the skill-to-Elo curve of the AI at the arena's budget, one row per skill, ascending from
/// `AI_SKILL_MIN` to `AI_SKILL_MAX`: the Elo a seat at that skill is expected to hold, the reference (full
/// skill) at `SKILL_ELO_ANCHOR`. The rows are measured: `cargo jackioh arena` games of each skill against
/// the reference and the random policy, scored as Elo gaps and rounded to 10 (`crates/server/README.md`,
/// "Skill to Elo"). A new best AI or shipped set is measured again and pasted over, or by R748000's
/// calibration, whose readings of the strengths as built are the rows since generation 13 (with the skill
/// miss since R2214000); `bot-calibrate --write` rewrites them (docs/bot-calibration.md). Live Glicko
/// ratings (R603) are the ongoing calibration.
pub const SKILL_ELO_TABLE: &[(f64, f64)] = &[
    (0.0, 1486.0),
    (0.25, 1539.0),
    (0.5, 1627.0),
    (0.75, 1721.0),
    (1.0, SKILL_ELO_ANCHOR),
];

/// R747000: the Elo a seat at `skill` is expected to hold, by straight lines between `SKILL_ELO_TABLE` rows;
/// a skill outside the range reads as the end it is past (`clamp_skill`).
pub fn expected_elo_for_skill(skill: f64) -> f64 {
    let skill = jackioh_ai::clamp_skill(skill);
    for pair in SKILL_ELO_TABLE.windows(2) {
        let ((low_skill, low_elo), (high_skill, high_elo)) = (pair[0], pair[1]);
        if skill <= high_skill {
            return low_elo + (high_elo - low_elo) * (skill - low_skill) / (high_skill - low_skill);
        }
    }
    SKILL_ELO_TABLE.last().map_or(SKILL_ELO_ANCHOR, |&(_, elo)| elo)
}

/// R1454: the pool never holds fewer active bots than this. R2778001: 40, so a grinding player
/// never runs out of free bots outside their last `BOT_RECENT_OPPONENTS`.
pub const BOT_POOL_MIN: usize = 40;

/// R1454: nor more than this (R2778001: 400).
pub const BOT_POOL_MAX: usize = 400;

/// R1454: active bots per person who finished a live game in the last `BOT_POOL_ACTIVE_WINDOW_DAYS`, before
/// the clamp (R2778001: 1).
pub const BOT_POOL_PER_WEEKLY_ACTIVE: f64 = 1.0;

/// R1454: the window "weekly active" counts people over.
pub const BOT_POOL_ACTIVE_WINDOW_DAYS: i64 = 7;

/// R1555000: the place among the season's placed people (best rating first) whose rating starts the top bots'
/// grind, so one person far ahead does not.
pub const BOT_GRIND_REFERENCE_RANK: usize = 3;

/// R1555000: the grind starts at a refresh when that person is more than this above every active bot.
pub const BOT_GRIND_GAP: f64 = 200.0;

/// R1555000: it stops once a bot is within `BOT_GRIND_GAP` less this of them (no flapping).
pub const BOT_GRIND_HYSTERESIS: f64 = 100.0;

/// R1555000: how many of the highest-rated active bots grind.
pub const BOT_GRINDERS: usize = 3;

/// R1555000: the hours a day a grinder is on, instead of its own schedule's when fewer.
pub const BOT_GRIND_ACTIVE_HOURS: i32 = 20;

/// R1555000: the least time from one bot-vs-bot match ending to the next one's kickoff.
pub const BOT_VS_BOT_MIN_GAP_SECONDS: i64 = 300;

/// R1453, R641000: the shortest a ticket of any mode waits before it may pair with a bot.
pub const BOT_FALLBACK_MIN_SECONDS: i64 = 15;

/// R1453: the longest; each ticket's wait is drawn from its id and the server's key between the two.
pub const BOT_FALLBACK_MAX_SECONDS: i64 = 40;

/// R1453: a player is not paired with a bot they faced in this many of their last games.
pub const BOT_RECENT_OPPONENTS: usize = 5;

/// R1454: the fewest hours a day a bot is on (`bots.active_hours`; R2778001: 12); a bot drawn
/// earlier keeps its schedule.
pub const BOT_ACTIVE_HOURS_MIN: i32 = 12;

/// R1454: the most hours a day a bot is on (R2778001: 18), under `BOT_GRIND_ACTIVE_HOURS`.
pub const BOT_ACTIVE_HOURS_MAX: i32 = 18;

/// R1454: hours in the day a bot's schedule wraps around (UTC).
pub const BOT_HOURS_PER_DAY: i32 = 24;

/// R1452: the range of a bot's speed, a multiple of its drawn think time (`bots.speed`).
pub const BOT_SPEED_MIN: f64 = 0.75;

pub const BOT_SPEED_MAX: f64 = 1.35;

/// R1454: the range of Best-of-1 decks a bot carries.
pub const BOT_DECKS_MIN: usize = 2;

pub const BOT_DECKS_MAX: usize = 3;

/// R1454: how many decks the pool tries in all to find a bot's legal ones.
pub const BOT_DECK_DRAW_ATTEMPTS: usize = 20;

/// R1454: the range of a bot's account age (profile `created_at`), in days.
pub const BOT_ACCOUNT_AGE_MIN_DAYS: i64 = 1;

pub const BOT_ACCOUNT_AGE_MAX_DAYS: i64 = 180;

/// R1454: the share of bots keeping the `Player#n` name a new account gets, as people do who skip the
/// username prompt (R1435).
pub const BOT_DEFAULT_USERNAME_SHARE: f64 = 0.3;

/// R1454: one shape a bot's username may take, filled from the word lists in `crates/shared/src/bots/names/`.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum BotNameShape {
    Bare,
    Lower,
    Camel,
    LowerPair,
    SnakePair,
    LowerPairDigits,
    Digits,
    LowerDigits,
    SnakeDigits,
    /// the word inside `xX…Xx` (or `xX_…_Xx`).
    Xx,
    Prefix,
    Suffix,
    FanSuffix,
    FanPrefix,
    /// the word in leetspeak (`a→4`, `e→3`, `o→0`, `i→1`).
    Leet,
    Stretch,
    /// the word with its last letter doubled or an `ii`/`zz`/`_` ending.
    Doubled,
    /// nonsense syllables from the consonant-vowel table.
    Syllables,
    /// the given name with an initial (`LuisM`, `Luis_M`).
    Initial,
    /// the given name's diminutive (`Luisito`, `Lucita`).
    Diminutive,
    /// the given name (or diminutive) with `Gamer` and maybe a year.
    Gamer,
    /// the word with the first `BOT_NAME_COMPOUND_LETTERS` letters of the lead word.
    Compound,
}

/// R1454: the share of named bots whose username comes from each register (plain words, nonsense, gamer
/// filler, edgy, anime, Han, pinyin, given names, crude, other references, politics); `BOT_NAME_LUIS_SHARE`
/// is apart.
pub const BOT_NAME_SHARE_PLAIN: f64 = 0.22;

pub const BOT_NAME_SHARE_NONSENSE: f64 = 0.08;

pub const BOT_NAME_SHARE_GAMER: f64 = 0.05;

pub const BOT_NAME_SHARE_EDGY: f64 = 0.12;

pub const BOT_NAME_SHARE_ANIME: f64 = 0.13;

pub const BOT_NAME_SHARE_CHINESE_HAN: f64 = 0.05;

pub const BOT_NAME_SHARE_CHINESE_PINYIN: f64 = 0.05;

pub const BOT_NAME_SHARE_GIVEN: f64 = 0.06;

pub const BOT_NAME_SHARE_CRUDE: f64 = 0.09;

pub const BOT_NAME_SHARE_OTHER_REFS: f64 = 0.06;

pub const BOT_NAME_SHARE_POLITICS: f64 = 0.06;

/// R1454: the share of all bots named Luis, the ladder's commonest given name (about four in a pool of 200,
/// later ones `Luis#1`, `Luis#2`, …).
pub const BOT_NAME_LUIS_SHARE: f64 = 0.02;

/// R1454: how many names the bot's register draws before it keeps its `Player#n`.
pub const BOT_NAME_DRAW_ATTEMPTS: usize = 10;

/// R1454: the range of a two-digit number a `{word}{digits}` shape draws.
pub const BOT_NAME_TWO_DIGIT_MIN: i64 = 10;

pub const BOT_NAME_TWO_DIGIT_MAX: i64 = 99;

/// R1454: the range of birth years a `{word}{digits}` shape draws.
pub const BOT_NAME_BIRTH_YEAR_MIN: i64 = 1985;

pub const BOT_NAME_BIRTH_YEAR_MAX: i64 = 2012;

/// R1454: the range of extra repeats a stretched letter draws.
pub const BOT_NAME_STRETCH_MIN: i64 = 2;

pub const BOT_NAME_STRETCH_MAX: i64 = 5;

/// R1454: the range of syllables a nonsense shape draws.
pub const BOT_NAME_SYLLABLES_MIN: i64 = 1;

pub const BOT_NAME_SYLLABLES_MAX: i64 = 3;

/// R1454: the share of drawn numbers that are a birth year.
pub const BOT_NAME_YEAR_SHARE: f64 = 0.35;

/// R1454: the share of drawn numbers that are a filler number (`69`, `420`, …).
pub const BOT_NAME_FILLER_NUMBER_SHARE: f64 = 0.2;

/// R1454: the share of drawn Chinese numbers that are a birth year.
pub const BOT_NAME_CHINESE_YEAR_SHARE: f64 = 0.3;

/// R1454: how many letters of the lead word a `Compound` shape keeps.
pub const BOT_NAME_COMPOUND_LETTERS: usize = 3;

/// R1454: the filler numbers a `{word}{digits}` shape draws from.
pub const BOT_NAME_FILLER_NUMBERS: &[i64] = &[69, 420, 1337, 666, 777, 999, 123, 360, 101];

/// R1454: the numbers a Chinese shape draws from (the Chinese-internet set).
pub const BOT_NAME_CHINESE_NUMBERS: &[i64] = &[520, 1314, 666, 999, 8, 233, 2333, 521];

/// R1454: the weighted shapes each register draws (`BOT_NAME_SHAPES_*`).
pub const BOT_NAME_SHAPES_PLAIN: &[(BotNameShape, f64)] = &[
    (BotNameShape::Camel, 0.28),
    (BotNameShape::LowerPair, 0.10),
    (BotNameShape::SnakePair, 0.08),
    (BotNameShape::LowerPairDigits, 0.06),
    (BotNameShape::Digits, 0.14),
    (BotNameShape::LowerDigits, 0.09),
    (BotNameShape::Prefix, 0.07),
    (BotNameShape::Suffix, 0.06),
    (BotNameShape::Leet, 0.05),
    (BotNameShape::Stretch, 0.04),
    (BotNameShape::Doubled, 0.03),
];

pub const BOT_NAME_SHAPES_NONSENSE: &[(BotNameShape, f64)] = &[
    (BotNameShape::Bare, 0.25),
    (BotNameShape::Syllables, 0.30),
    (BotNameShape::Digits, 0.12),
    (BotNameShape::Camel, 0.08),
    (BotNameShape::Stretch, 0.08),
    (BotNameShape::Doubled, 0.06),
    (BotNameShape::Xx, 0.06),
    (BotNameShape::LowerDigits, 0.05),
];

pub const BOT_NAME_SHAPES_GAMER: &[(BotNameShape, f64)] = &[
    (BotNameShape::Camel, 0.30),
    (BotNameShape::LowerPair, 0.10),
    (BotNameShape::Bare, 0.10),
    (BotNameShape::Digits, 0.15),
    (BotNameShape::Prefix, 0.10),
    (BotNameShape::Xx, 0.10),
    (BotNameShape::Stretch, 0.10),
    (BotNameShape::Doubled, 0.05),
];

pub const BOT_NAME_SHAPES_EDGY: &[(BotNameShape, f64)] = &[
    (BotNameShape::Camel, 0.25),
    (BotNameShape::LowerPair, 0.08),
    (BotNameShape::SnakePair, 0.05),
    (BotNameShape::Bare, 0.07),
    (BotNameShape::Digits, 0.12),
    (BotNameShape::Xx, 0.12),
    (BotNameShape::Prefix, 0.08),
    (BotNameShape::Leet, 0.10),
    (BotNameShape::Stretch, 0.03),
    (BotNameShape::Doubled, 0.05),
    (BotNameShape::Suffix, 0.05),
];

pub const BOT_NAME_SHAPES_REFERENCE: &[(BotNameShape, f64)] = &[
    (BotNameShape::Bare, 0.25),
    (BotNameShape::Lower, 0.08),
    (BotNameShape::FanSuffix, 0.20),
    (BotNameShape::FanPrefix, 0.06),
    (BotNameShape::SnakeDigits, 0.10),
    (BotNameShape::Digits, 0.10),
    (BotNameShape::Xx, 0.08),
    (BotNameShape::Leet, 0.05),
    (BotNameShape::Camel, 0.04),
    (BotNameShape::Doubled, 0.04),
];

pub const BOT_NAME_SHAPES_CRUDE: &[(BotNameShape, f64)] = &[
    (BotNameShape::Bare, 0.35),
    (BotNameShape::Lower, 0.10),
    (BotNameShape::Digits, 0.15),
    (BotNameShape::SnakeDigits, 0.05),
    (BotNameShape::Xx, 0.10),
    (BotNameShape::Suffix, 0.08),
    (BotNameShape::Prefix, 0.05),
    (BotNameShape::Leet, 0.07),
    (BotNameShape::Doubled, 0.05),
];

pub const BOT_NAME_SHAPES_POLITICS: &[(BotNameShape, f64)] = &[
    (BotNameShape::Bare, 0.55),
    (BotNameShape::Lower, 0.10),
    (BotNameShape::Digits, 0.15),
    (BotNameShape::FanSuffix, 0.12),
    (BotNameShape::FanPrefix, 0.08),
];

pub const BOT_NAME_SHAPES_GIVEN: &[(BotNameShape, f64)] = &[
    (BotNameShape::Bare, 0.22),
    (BotNameShape::LowerDigits, 0.18),
    (BotNameShape::Digits, 0.08),
    (BotNameShape::Initial, 0.12),
    (BotNameShape::Diminutive, 0.10),
    (BotNameShape::Gamer, 0.06),
    (BotNameShape::Prefix, 0.08),
    (BotNameShape::Compound, 0.06),
    (BotNameShape::Xx, 0.06),
    (BotNameShape::Lower, 0.04),
];

pub const BOT_NAME_SHAPES_CHINESE_HAN: &[(BotNameShape, f64)] =
    &[(BotNameShape::Bare, 0.55), (BotNameShape::Digits, 0.45)];

pub const BOT_NAME_SHAPES_CHINESE_PINYIN: &[(BotNameShape, f64)] = &[
    (BotNameShape::Camel, 0.25),
    (BotNameShape::LowerPair, 0.15),
    (BotNameShape::SnakePair, 0.12),
    (BotNameShape::LowerPairDigits, 0.18),
    (BotNameShape::LowerDigits, 0.20),
    (BotNameShape::Lower, 0.10),
];

/// R1452: the first-move prior until `THINK_TIME_FITS` has a fit: mean of `ln(think_ms)`.
pub const BOT_THINK_PRIOR_FIRST_MU: f64 = 8.7;

/// R1452: the first move's prior deviation of `ln(think_ms)`.
pub const BOT_THINK_PRIOR_FIRST_SIGMA: f64 = 0.6;

/// R1452: the later moves' prior mean of `ln(think_ms)`.
pub const BOT_THINK_PRIOR_LATER_MU: f64 = 7.8;

/// R1452: the later moves' prior deviation of `ln(think_ms)`.
pub const BOT_THINK_PRIOR_LATER_SIGMA: f64 = 0.7;

/// R639000: a hand-set prior for one action kind (an `ActionType` literal) in any place of the turn, ahead of
/// the first and later priors until `THINK_TIME_FITS` has a fit: mean, deviation of `ln(think_ms)`.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct ThinkTimePrior {
    pub action_kind: &'static str,
    pub mu: f64,
    pub sigma: f64,
}

/// R639000: the kinds a person takes longer or shorter over than a play: a mulligan (about 9 s, R266), a draw
/// offer's answer and a concession.
pub const BOT_THINK_PRIORS: &[ThinkTimePrior] = &[
    ThinkTimePrior {
        action_kind: "mulligan",
        mu: 9.1,
        sigma: 0.5,
    },
    ThinkTimePrior {
        action_kind: "answerDraw",
        mu: 8.0,
        sigma: 0.6,
    },
    ThinkTimePrior {
        action_kind: "concede",
        mu: 8.3,
        sigma: 0.6,
    },
];

/// R639000: the `ln(legal_count)` the priors are centered on, as a fit's `ln_legal_mean` is.
pub const BOT_THINK_PRIOR_LN_LEGAL_MEAN: f64 = 2.0;

/// R639000: the range a bot's aim arrow shows before a targeted play or attack; the least is not under
/// `AIM_RELAY_INTERVAL_MS`, so the relay sends the aim first.
pub const BOT_AIM_LEAD_MIN_MS: i64 = 250;

pub const BOT_AIM_LEAD_MAX_MS: i64 = 600;

/// R639000: the shortest a bot stays on a finished ranked match (R672) for a rematch.
pub const BOT_REMATCH_LINGER_MIN_MS: i64 = 4_000;

/// R639000: the longest; always well inside `REMATCH_OFFER_TTL_MS`.
pub const BOT_REMATCH_LINGER_MAX_MS: i64 = 15_000;

/// R639000: the shortest a bot waits before offering a rematch or meeting a person's offer.
pub const BOT_REMATCH_DELAY_MIN_MS: i64 = 1_500;

/// R639000: the longest; under `BOT_REMATCH_LINGER_MIN_MS`, so an offer goes inside the linger.
pub const BOT_REMATCH_DELAY_MAX_MS: i64 = 3_500;

/// R641000: the soonest a bot in a Conquest series makes its sealed pick after the pick phase opens.
pub const BOT_PICK_DELAY_MIN_MS: i64 = 4_000;

/// R641000: the latest; with one more series sweep (`SERIES_SWEEP_INTERVAL_SECONDS`) inside
/// `SERIES_PICK_SECONDS`.
pub const BOT_PICK_DELAY_MAX_MS: i64 = 20_000;

/// R641000: the share of a bot's picks that follow its rule (fastest deck on the play, slowest on the draw);
/// the rest are uniform over decks that have not won.
pub const BOT_PICK_RULE_SHARE: f64 = 0.75;

/// R1452: the range of time a bot takes to move, decision included.
pub const BOT_THINK_MIN_MS: i64 = 600;

pub const BOT_THINK_MAX_MS: i64 = 30_000;

/// R1452: what a bot leaves on its acting clock (R79) when it decides or waits.
pub const BOT_CLOCK_MARGIN_MS: i64 = 5_000;

/// R1452: the wall-clock cap on a bot's decision (`should_stop`), then it plays the best line so far; less
/// when under this is left on its clock past `BOT_CLOCK_MARGIN_MS`.
pub const BOT_DECISION_DEADLINE_MS: i64 = 4_000;

// ---------------------------------------------------------------------------------------------
// Ladder bots' cosmetics (SPEC §14.2, R1834005, R1834006): a loadout drawn as a person's from a
// wardrobe drawn from the pool's seed (`bots::cosmetics`), so a seat looks like a person's (R1452) while the
// bot owns nothing (R1454). Fits are pasted from `jackioh-server cosmetics-fit` into `BOT_COSMETIC_FITS`;
// priors are hand-set until a fit replaces them. Cosmetic only: none reaches the engine, log or search.
// ---------------------------------------------------------------------------------------------

/// R1834006: the fewest seats an age bucket's row needs before it replaces the prior.
pub const BOT_COSMETIC_FIT_MIN_SAMPLES: usize = 30;
/// R1834005: the fewest people who must own a cosmetic (on that card, for a per-card one) before a bot may.
pub const BOT_COSMETIC_MIN_OWNERS: i64 = 20;
/// R1834005: the fewest days since a cosmetic was first granted to a person before a bot may own it.
pub const BOT_COSMETIC_MIN_AGE_DAYS: i64 = 14;
/// R1834005: a bot's cosmetics age (gain wardrobe items, change a slot) at most once in this many days.
pub const BOT_COSMETIC_REDRAW_DAYS: i64 = 7;
/// R1834005, R1834006: the account ages the fits are bucketed by, in days: one bucket up to each bound,
/// inclusive, and one past the last.
pub const BOT_COSMETIC_AGE_BUCKETS_DAYS: [i64; 3] = [7, 30, 90];
/// R1834005: the prior's share of seats wearing a slot's default; the rest split among the starters.
pub const BOT_COSMETIC_PRIOR_DEFAULT_SHARE: f64 = 0.55;
/// R1834005: the prior's share of seats picking something of their own for some card.
pub const BOT_COSMETIC_PRIOR_PER_CARD_SHARE: f64 = 0.2;
/// R1834005: the prior's mean number of cards picked, for a seat that picks any.
pub const BOT_COSMETIC_PRIOR_CARDS_PER_DECK: f64 = 3.0;
/// R1834005: the prior's share of seats printing a full art they own on a card of their deck.
pub const BOT_COSMETIC_PRIOR_FULL_ART_WEAR: f64 = 0.8;
/// R1834005: the prior's share of bots owning an eligible cosmetic no fitted row lists.
pub const BOT_COSMETIC_PRIOR_OWNERSHIP: f64 = 0.05;
/// R1834005: the chance each slot of a bot changes when its cosmetics age.
pub const BOT_COSMETIC_SLOT_CHANGE_SHARE: f64 = 0.1;

/// R1834006: how many people own a cosmetic, as a share of an age bucket's people: an account cosmetic on
/// the account (`card: None`), a per-card one (a full art included) on `card`.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct CosmeticOwnership {
    pub cosmetic: &'static str,
    pub card: Option<&'static str>,
    pub share: f64,
}

/// R1834006: an earned foil, finish or border on the one card a person owns it on: of seats whose person owns
/// `cosmetic` on `card` and whose deck holds it, the share whose card wears it.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct CosmeticWear {
    pub cosmetic: &'static str,
    pub card: &'static str,
    pub share: f64,
}

/// R1834005, R1834006: what people of one account age wear, over `samples` seats, for accounts up to
/// `max_age_days` old (`None`: older than every `BOT_COSMETIC_AGE_BUCKETS_DAYS` bound). `slots`: each
/// cosmetic's share of the seats wearing it in its kind's slot (a seat's six, defaults included; a kind
/// with none listed takes the prior's split). `per_card_share`: seats with a pick of their own on some
/// card; `cards_per_deck_mean`: cards such a seat picks; `card_picks`: each default's and starter's share
/// of those picks; `earned_wear`: each earned one's wear on its card (`CosmeticWear`; both empty: the
/// prior's split); `full_art_wear`: each full art's share of the seats that own it and play its card;
/// `ownership`: each non-starter's share of the bucket's people that own it.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct CosmeticFit {
    pub max_age_days: Option<i64>,
    pub samples: usize,
    pub slots: &'static [(&'static str, f64)],
    pub per_card_share: f64,
    pub cards_per_deck_mean: f64,
    pub card_picks: &'static [(&'static str, f64)],
    pub earned_wear: &'static [CosmeticWear],
    pub full_art_wear: &'static [(&'static str, f64)],
    pub ownership: &'static [CosmeticOwnership],
}

/// R1834006: the cosmetic fits, one per age bucket, pasted from `jackioh-server cosmetics-fit` (CLAUDE.md
/// rule 9); empty until enough matches froze a loadout. A bucket with no row, or under
/// `BOT_COSMETIC_FIT_MIN_SAMPLES`, draws from `BOT_COSMETIC_PRIOR`.
pub const BOT_COSMETIC_FITS: &[CosmeticFit] = &[];

/// R1834005: the hand-set prior every bucket draws from until a fit replaces it: no shares of its own (each
/// slot `BOT_COSMETIC_PRIOR_DEFAULT_SHARE` default, the rest split among starters), no card picks (a kind at
/// even odds), no full art wear (`BOT_COSMETIC_PRIOR_FULL_ART_WEAR`), no ownership
/// (`BOT_COSMETIC_PRIOR_OWNERSHIP`).
pub const BOT_COSMETIC_PRIOR: CosmeticFit = CosmeticFit {
    max_age_days: None,
    samples: 0,
    slots: &[],
    per_card_share: BOT_COSMETIC_PRIOR_PER_CARD_SHARE,
    cards_per_deck_mean: BOT_COSMETIC_PRIOR_CARDS_PER_DECK,
    card_picks: &[],
    earned_wear: &[],
    full_art_wear: &[],
    ownership: &[],
};

/// R645: the four personas a bot may be dealt (TS `PersonaName`). Never shown to the player.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "lowercase")]
pub enum PersonaName {
    Balanced,
    Polite,
    Bm,
    Silent,
}

impl PersonaName {
    /// R645: the name as TS spells it.
    pub fn as_str(self) -> &'static str {
        match self {
            PersonaName::Balanced => "balanced",
            PersonaName::Polite => "polite",
            PersonaName::Bm => "bm",
            PersonaName::Silent => "silent",
        }
    }
}

/// R645: the personas in deal order (TS `PERSONA_ORDER`): the weighted pick walks them in this order.
pub const PERSONA_NAMES: [PersonaName; 4] = [
    PersonaName::Balanced,
    PersonaName::Polite,
    PersonaName::Bm,
    PersonaName::Silent,
];

/// R645: the situations a persona may answer (TS `EmoteTrigger`), in the trigger table's order, which one
/// view step detects them in.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum EmoteTrigger {
    /// The mulligan phase just ended.
    MulliganEnd,
    /// The bot's turn started while it is ahead (health − the player's ≥ `lead_health`, or `lead_units`+
    /// more units).
    TurnStartAhead,
    /// The bot dealt `big_hit`+ damage to the player's hero in one hit.
    DealtBigHit,
    /// The bot killed the player's highest-attack unit.
    KilledTopUnit,
    /// The bot took `big_hit`+ damage to its hero in one hit.
    TookBigHit,
    /// The bot lost its highest-attack unit.
    LostTopUnit,
    /// The player's turn ran past `long_turn_ms` (once per turn).
    PlayerTurnLong,
    /// The player made a big play: `big_hit`+ damage to the bot's hero, or `kills_for_big_play`+ of its
    /// units in a turn.
    PlayerBigPlay,
    /// The player conceded, or the bot dealt lethal.
    MatchWon,
    /// The bot is about to lose.
    MatchLost,
}

/// R645: every trigger, in the table's order (TS `EMOTE_TRIGGERS`).
pub const EMOTE_TRIGGERS: [EmoteTrigger; 10] = [
    EmoteTrigger::MulliganEnd,
    EmoteTrigger::TurnStartAhead,
    EmoteTrigger::DealtBigHit,
    EmoteTrigger::KilledTopUnit,
    EmoteTrigger::TookBigHit,
    EmoteTrigger::LostTopUnit,
    EmoteTrigger::PlayerTurnLong,
    EmoteTrigger::PlayerBigPlay,
    EmoteTrigger::MatchWon,
    EmoteTrigger::MatchLost,
];

/// R645, R1344: the reply table's rows (TS `EmoteReplyKey`): what a player's emote is answered as.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum EmoteReplyKey {
    Greetings,
    Compliment,
    Taunt,
    Apology,
}

/// R645: every reply row, in the table's order (TS `EMOTE_REPLY_KEYS`).
pub const EMOTE_REPLY_KEYS: [EmoteReplyKey; 4] = [
    EmoteReplyKey::Greetings,
    EmoteReplyKey::Compliment,
    EmoteReplyKey::Taunt,
    EmoteReplyKey::Apology,
];

/// R645, R1344: one row of a persona's trigger or reply table: the chance a roll hits and the pool a hit
/// picks from, §6's own emotes first and verbatim, then the MN03 emoji of the same sense (R1344). A roll
/// picks only from the part of the pool the bot's dealt hand holds.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct PersonaRow {
    pub chance: f64,
    pub pool: &'static [EmoteId],
}

/// R645: a persona's caps: the most emotes within one of the bot's turns (`own_turn`) or the player's
/// (`other_turn`), and per match (`per_match`, TS `match`), the mulligan greeting and end-of-match emotes
/// exempt from the last.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PersonaCaps {
    pub own_turn: usize,
    pub other_turn: usize,
    pub per_match: usize,
}

/// R645: one persona's whole config (TS `PersonaSpec`). `triggers` and `replies` hold only the rows the
/// table gives it: an absent row (a dash) sends nothing and draws nothing.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct PersonaSpec {
    /// The share of bots dealt this persona; the four weights sum to 1.
    pub weight: f64,
    pub caps: PersonaCaps,
    pub triggers: &'static [(EmoteTrigger, PersonaRow)],
    pub replies: &'static [(EmoteReplyKey, PersonaRow)],
}

impl PersonaSpec {
    /// R645: the persona's row for `trigger`, or `None` for a dash.
    pub fn trigger(&self, trigger: EmoteTrigger) -> Option<&PersonaRow> {
        self.triggers
            .iter()
            .find(|(key, _)| *key == trigger)
            .map(|(_, row)| row)
    }

    /// R645: the persona's reply row for `key`, or `None` when it has none.
    pub fn reply(&self, key: EmoteReplyKey) -> Option<&PersonaRow> {
        self.replies
            .iter()
            .find(|(row_key, _)| *row_key == key)
            .map(|(_, row)| row)
    }
}

/// R645, R1344: the persona tables (TS `AI_PERSONAS`), in deal order. Absent rows send nothing;
/// R1344 adds the MN03 emoji after §6's emotes, and Polite never taunts.
pub const AI_PERSONAS: [(PersonaName, PersonaSpec); 4] = [
    (
        PersonaName::Balanced,
        PersonaSpec {
            weight: 0.4,
            caps: PersonaCaps {
                own_turn: 1,
                other_turn: 1,
                per_match: 8,
            },
            triggers: &[
                (
                    EmoteTrigger::MulliganEnd,
                    PersonaRow {
                        chance: 1.0,
                        pool: &[EmoteId::Greetings, EmoteId::Wave, EmoteId::Salute],
                    },
                ),
                (
                    EmoteTrigger::TurnStartAhead,
                    PersonaRow {
                        chance: 0.1,
                        pool: &[EmoteId::Threaten, EmoteId::Laugh, EmoteId::Yawn, EmoteId::Cool],
                    },
                ),
                (
                    EmoteTrigger::DealtBigHit,
                    PersonaRow {
                        chance: 0.35,
                        pool: &[EmoteId::Laugh, EmoteId::Threaten, EmoteId::WahWah, EmoteId::Fire],
                    },
                ),
                (
                    EmoteTrigger::KilledTopUnit,
                    PersonaRow {
                        chance: 0.2,
                        pool: &[EmoteId::Laugh, EmoteId::WahWah, EmoteId::Skull],
                    },
                ),
                (
                    EmoteTrigger::TookBigHit,
                    PersonaRow {
                        chance: 0.25,
                        pool: &[
                            EmoteId::Oops,
                            EmoteId::Sob,
                            EmoteId::Angry,
                            EmoteId::Sweat,
                            EmoteId::Gasp,
                        ],
                    },
                ),
                (
                    EmoteTrigger::LostTopUnit,
                    PersonaRow {
                        chance: 0.15,
                        pool: &[
                            EmoteId::Sob,
                            EmoteId::Angry,
                            EmoteId::Oops,
                            EmoteId::Facepalm,
                            EmoteId::Shrug,
                        ],
                    },
                ),
                (
                    EmoteTrigger::PlayerTurnLong,
                    PersonaRow {
                        chance: 0.2,
                        pool: &[EmoteId::Yawn, EmoteId::Thinking],
                    },
                ),
                (
                    EmoteTrigger::MatchWon,
                    PersonaRow {
                        chance: 0.4,
                        pool: &[
                            EmoteId::WahWah,
                            EmoteId::Laugh,
                            EmoteId::WellPlayed,
                            EmoteId::Party,
                            EmoteId::Salute,
                        ],
                    },
                ),
                (
                    EmoteTrigger::MatchLost,
                    PersonaRow {
                        chance: 1.0,
                        pool: &[EmoteId::WellPlayed, EmoteId::Salute, EmoteId::Clap],
                    },
                ),
            ],
            replies: &[
                (
                    EmoteReplyKey::Greetings,
                    PersonaRow {
                        chance: 0.7,
                        pool: &[EmoteId::Greetings, EmoteId::Wave],
                    },
                ),
                (
                    EmoteReplyKey::Compliment,
                    PersonaRow {
                        chance: 0.3,
                        pool: &[EmoteId::Thanks, EmoteId::ThumbsUp],
                    },
                ),
                (
                    EmoteReplyKey::Taunt,
                    PersonaRow {
                        chance: 0.25,
                        pool: &[
                            EmoteId::Laugh,
                            EmoteId::WahWah,
                            EmoteId::Yawn,
                            EmoteId::Threaten,
                            EmoteId::Cool,
                        ],
                    },
                ),
            ],
        },
    ),
    (
        PersonaName::Polite,
        PersonaSpec {
            weight: 0.25,
            caps: PersonaCaps {
                own_turn: 1,
                other_turn: 1,
                per_match: 6,
            },
            triggers: &[
                (
                    EmoteTrigger::MulliganEnd,
                    PersonaRow {
                        chance: 1.0,
                        pool: &[EmoteId::Greetings, EmoteId::Wave, EmoteId::Salute],
                    },
                ),
                (
                    EmoteTrigger::DealtBigHit,
                    PersonaRow {
                        chance: 0.15,
                        pool: &[EmoteId::Oops, EmoteId::Sweat],
                    },
                ),
                (
                    EmoteTrigger::TookBigHit,
                    PersonaRow {
                        chance: 0.3,
                        pool: &[EmoteId::WellPlayed, EmoteId::Oops, EmoteId::Clap, EmoteId::Gasp],
                    },
                ),
                (
                    EmoteTrigger::LostTopUnit,
                    PersonaRow {
                        chance: 0.2,
                        pool: &[EmoteId::WellPlayed, EmoteId::Clap],
                    },
                ),
                (
                    EmoteTrigger::PlayerBigPlay,
                    PersonaRow {
                        chance: 0.4,
                        pool: &[EmoteId::WellPlayed, EmoteId::Clap, EmoteId::ThumbsUp],
                    },
                ),
                (
                    EmoteTrigger::MatchWon,
                    PersonaRow {
                        chance: 1.0,
                        pool: &[EmoteId::WellPlayed, EmoteId::Salute, EmoteId::Heart],
                    },
                ),
                (
                    EmoteTrigger::MatchLost,
                    PersonaRow {
                        chance: 1.0,
                        pool: &[EmoteId::WellPlayed, EmoteId::Clap, EmoteId::Salute],
                    },
                ),
            ],
            replies: &[
                (
                    EmoteReplyKey::Greetings,
                    PersonaRow {
                        chance: 1.0,
                        pool: &[EmoteId::Greetings, EmoteId::Wave],
                    },
                ),
                (
                    EmoteReplyKey::Compliment,
                    PersonaRow {
                        chance: 0.8,
                        pool: &[EmoteId::Thanks, EmoteId::Heart, EmoteId::ThumbsUp],
                    },
                ),
                (
                    EmoteReplyKey::Taunt,
                    PersonaRow {
                        chance: 0.3,
                        pool: &[EmoteId::Oops, EmoteId::Greetings, EmoteId::Shrug],
                    },
                ),
                (
                    EmoteReplyKey::Apology,
                    PersonaRow {
                        chance: 0.5,
                        pool: &[EmoteId::Thanks, EmoteId::ThumbsUp],
                    },
                ),
            ],
        },
    ),
    (
        PersonaName::Bm,
        PersonaSpec {
            weight: 0.2,
            caps: PersonaCaps {
                own_turn: 2,
                other_turn: 2,
                per_match: 20,
            },
            triggers: &[
                (
                    EmoteTrigger::MulliganEnd,
                    PersonaRow {
                        chance: 1.0,
                        pool: &[EmoteId::Threaten, EmoteId::Laugh, EmoteId::Cool, EmoteId::Skull],
                    },
                ),
                (
                    EmoteTrigger::TurnStartAhead,
                    PersonaRow {
                        chance: 0.5,
                        pool: &[
                            EmoteId::Threaten,
                            EmoteId::Laugh,
                            EmoteId::Yawn,
                            EmoteId::WahWah,
                            EmoteId::Cool,
                        ],
                    },
                ),
                (
                    EmoteTrigger::DealtBigHit,
                    PersonaRow {
                        chance: 0.8,
                        pool: &[
                            EmoteId::Laugh,
                            EmoteId::WahWah,
                            EmoteId::Threaten,
                            EmoteId::Fire,
                            EmoteId::Skull,
                        ],
                    },
                ),
                (
                    EmoteTrigger::KilledTopUnit,
                    PersonaRow {
                        chance: 0.6,
                        pool: &[EmoteId::Laugh, EmoteId::WahWah, EmoteId::Yawn, EmoteId::Skull],
                    },
                ),
                (
                    EmoteTrigger::TookBigHit,
                    PersonaRow {
                        chance: 0.4,
                        pool: &[EmoteId::Angry, EmoteId::Threaten],
                    },
                ),
                (
                    EmoteTrigger::LostTopUnit,
                    PersonaRow {
                        chance: 0.3,
                        pool: &[EmoteId::Angry],
                    },
                ),
                (
                    EmoteTrigger::PlayerTurnLong,
                    PersonaRow {
                        chance: 0.7,
                        pool: &[EmoteId::Yawn],
                    },
                ),
                (
                    EmoteTrigger::MatchWon,
                    PersonaRow {
                        chance: 1.0,
                        pool: &[EmoteId::WahWah, EmoteId::Laugh, EmoteId::Party, EmoteId::Cool],
                    },
                ),
                (
                    EmoteTrigger::MatchLost,
                    PersonaRow {
                        chance: 0.5,
                        pool: &[EmoteId::Sob, EmoteId::Angry],
                    },
                ),
            ],
            replies: &[
                (
                    EmoteReplyKey::Greetings,
                    PersonaRow {
                        chance: 0.6,
                        pool: &[EmoteId::Threaten, EmoteId::Laugh, EmoteId::Cool],
                    },
                ),
                (
                    EmoteReplyKey::Compliment,
                    PersonaRow {
                        chance: 0.4,
                        pool: &[EmoteId::Yawn, EmoteId::Cool],
                    },
                ),
                (
                    EmoteReplyKey::Taunt,
                    PersonaRow {
                        chance: 0.9,
                        pool: &[
                            EmoteId::Laugh,
                            EmoteId::WahWah,
                            EmoteId::Yawn,
                            EmoteId::Threaten,
                            EmoteId::Skull,
                            EmoteId::Fire,
                        ],
                    },
                ),
                (
                    EmoteReplyKey::Apology,
                    PersonaRow {
                        chance: 0.7,
                        pool: &[EmoteId::Laugh, EmoteId::WahWah],
                    },
                ),
            ],
        },
    ),
    (
        PersonaName::Silent,
        PersonaSpec {
            weight: 0.15,
            caps: PersonaCaps {
                own_turn: 0,
                other_turn: 0,
                per_match: 0,
            },
            triggers: &[],
            replies: &[],
        },
    ),
];

/// R645: `name`'s row of `AI_PERSONAS` (every persona has one).
pub fn persona_spec(name: PersonaName) -> &'static PersonaSpec {
    let table: &'static [(PersonaName, PersonaSpec); 4] = &AI_PERSONAS;
    match table.iter().find(|(key, _)| *key == name) {
        Some((_, spec)) => spec,
        None => panic!("persona {} has no table", name.as_str()),
    }
}

/// R645: the deal reads each weight in thousandths, whole-number thresholds that keep a draw of 0.85 in
/// Silent despite floating-point summation.
pub const PERSONA_DEAL_STEPS: f64 = 1000.0;

/// The shape of `AI_EMOTE` (SURFACE §4.2). The integer types are the view's and the events' (`i32` for
/// `HeroView.health` and `GameEvent::Damage`'s `amount`; `usize` for unit counts), so checks need no casts.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AiEmoteConfig {
    pub lead_health: i32,
    pub lead_units: usize,
    pub big_hit: i32,
    pub kills_for_big_play: usize,
    pub long_turn_ms: i64,
    pub delay_min_ms: f64,
    pub delay_max_ms: f64,
}

/// R645: the trigger table's thresholds and timings (TS `AI_EMOTE`): "its health − yours ≥ 10, or 3+ more
/// units", "10+ damage to a hero in one hit", "you kill 2+ of its units in one turn", "your turn runs past
/// 45 s (once per turn)", and "a random 0.8–2.5 s delay" every rolled emote waits inside.
pub const AI_EMOTE: AiEmoteConfig = AiEmoteConfig {
    lead_health: 10,
    lead_units: 3,
    big_hit: 10,
    kills_for_big_play: 2,
    long_turn_ms: 45_000,
    delay_min_ms: 800.0,
    delay_max_ms: 2500.0,
};

// Duos co-op's clocks: SPEC S6, B2, B36, B38 (`host::duos`).

/// S6, B38: how long a round of a team with a person in it runs. On expiry every round seat that has not
/// ended has its prompts answered by the AI and its turn ended (`host::duos`).
pub const DUOS_ROUND_CLOCK_MS: i64 = 90_000;
/// S6: a prompt a person holds outside a round clock of their own (the AI team's round, or after the
/// person ended): on expiry the AI answers it.
pub const DUOS_PROMPT_CLOCK_MS: i64 = 30_000;
/// S6, B2: one deadline over the four open mulligans; on expiry the AI answers every one a person
/// still owes.
pub const DUOS_MULLIGAN_CLOCK_MS: i64 = 45_000;
/// S6, B36: how long each AI-played seat waits before each action it owes, so a person can follow.
pub const DUOS_AI_STEP_DELAY_MS: i64 = 700;

// A Battlegrounds lobby's pace (SPEC §18.1, #9256); its phases' seconds are `jackioh_run::config`'s.

/// R9256000: what a combat's playback takes before its first attack, and for each attack or other step (R9254008).
/// R9262005: a second or more for each step of a fight, its slow first and last blows (R9952000) and its damage aside.
pub const BG_PLAYBACK_LEAD_MS: i64 = 7_000;
pub const BG_PLAYBACK_ATTACK_MS: i64 = 1_500;
/// R9256000: how often each bot takes one action.
pub const BG_BOT_INTERVAL_MS: i64 = 2_000;
/// R9256001: the strength of the bot that plays for a person who left: the middle one (R9250001).
pub const BG_TAKEOVER_STRENGTH: usize = 3;

// Ranked Battlegrounds (SPEC §18.13, #9257): `src/ranked/battlegrounds.rs`.

/// R9257001: the most volatile a Battlegrounds rating gets, a new player's. A game's seven results come from one
/// place and so agree: uncapped, a settled player's volatility never stops rising.
pub const BG_RATING_VOLATILITY_MAX: f64 = RATING_VOLATILITY_START;
/// R9257000: the bots that fill a lobby are drawn from this many times the seats left, the nearest by rating.
pub const BG_BOT_DRAW_FACTOR: usize = 2;
/// R9257002: how long after its last rated game a bot plays one with other bots (2 hours), so the games the
/// leaderboard shows of it are a player's and not a program's.
pub const BG_BOT_REST_SECONDS: i64 = 7_200;
/// R9259004: the fewest games a hero is ranked from among a person's best.
pub const BG_BEST_HERO_MIN_GAMES: i64 = 3;

// ---------------------------------------------------------------------------------------------
// The collection economy's rolls (SPEC §14): drop tables, pity, token bars, cosmetic packs and the
// set-track curve that `economy` decides with. The server re-exports every one, so `serverConfig.ts`
// (`tests/export_config.rs`) and its code name them.
// ---------------------------------------------------------------------------------------------

/// SPEC §11 R633: the longest text value, in characters (a station or an intensity name).
pub const PLAYER_SETTINGS_TEXT_MAX_LENGTH: usize = 40;
/// SPEC §14.3: the name a request gives the global card pack; a set's pack goes by its set's name.
pub const GLOBAL_PACK_NAME: &str = "global";
/// The shape of `CARD_TIER_WEIGHTS` and `COSMETIC_TIER_WEIGHTS` (SPEC §14.3, R1339000): the integer weight
/// out of `TIER_WEIGHT_TOTAL` of each tier above the lowest, so a tier's chance in one roll is its weight
/// over the total. The lowest tier, Common, is the fallback: it takes the weight left, computed and never
/// stored, so raising one tier takes from it alone.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TierWeights {
    pub rare: u32,
    pub epic: u32,
    pub legendary: u32,
    pub mythic: u32,
}

impl TierWeights {
    /// The set tiers' weights summed: what the fallback's weight is `TIER_WEIGHT_TOTAL` less.
    pub const fn set_total(&self) -> u32 {
        self.rare + self.epic + self.legendary + self.mythic
    }
}

/// The shape of `TOKEN_BAR_POINTS_BY_CARD_RARITY` and `TOKEN_BAR_POINTS_BY_COSMETIC_RARITY` (SPEC §14.5,
/// R1953000, R1999000): the token bar points each opened slot adds for each rarity it can roll.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RarityPoints {
    pub common: i64,
    pub rare: i64,
    pub epic: i64,
    pub legendary: i64,
    pub mythic: i64,
}

/// The shape of `PACK_UNOWNED_WEIGHTS` and `COSMETIC_PACK_CARD_WEIGHTS` (SPEC §14.3, §14.6): a card's
/// weight is its side's number, so an unowned card is drawn `unowned / owned` times as often as an owned
/// one of its rarity in a card pack, and an owned one `owned / unowned` times as often in a cosmetic pack.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PackUnownedWeights {
    pub owned: f64,
    pub unowned: f64,
}

/// One step of `COSMETIC_TOKEN_CYCLE` (SPEC §14.5): a cosmetic token of that rarity, or a cosmetic pack.
/// Serialized lower-camel for the client (`cosmeticPack`).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum CosmeticTokenStep {
    Rare,
    Epic,
    Legendary,
    CosmeticPack,
}

impl CosmeticTokenStep {
    /// SPEC §14.5, R2728000: the cosmetic token bar's points this step takes to pay.
    pub const fn bar_size(self) -> i64 {
        match self {
            Self::Rare => COSMETIC_TOKEN_BAR_SIZE_RARE,
            Self::Epic => COSMETIC_TOKEN_BAR_SIZE_EPIC,
            Self::Legendary => COSMETIC_TOKEN_BAR_SIZE_LEGENDARY,
            Self::CosmeticPack => COSMETIC_TOKEN_BAR_SIZE_PACK,
        }
    }
}

/// SPEC §14.3: the slots of a card pack, the Rare-or-better slot one of them.
pub const PACK_SLOTS: usize = 5;
/// SPEC §14.3: how a slot's card draw leans toward cards the account does not own: an unowned card weighs
/// four times an owned one of its rarity, so early packs complete a collection and late ones feed the bars.
pub const PACK_UNOWNED_WEIGHTS: PackUnownedWeights = PackUnownedWeights {
    owned: 1.0,
    unowned: 4.0,
};
/// SPEC §14.3, R1339000: the fixed total every tier weight table is out of: one roll is one integer draw
/// below it.
pub const TIER_WEIGHT_TOTAL: u32 = 1000;
/// SPEC §14.3, R1339000: a card pack slot's card rarity: Rare 300, Epic 70, Legendary 20, Mythic
/// 10, so Common is 600. Per pack before pity, five slots hold an Epic in 1 − (1 − 70/1000)^5 = 30.4% of
/// packs, a Legendary in 9.6% and a Mythic in 4.9%.
pub const CARD_TIER_WEIGHTS: TierWeights = TierWeights {
    rare: 300,
    epic: 70,
    legendary: 20,
    mythic: 10,
};
/// SPEC §14.3, §14.6, R1339000: the cosmetic rarity of a duplicate's cosmetic and of a cosmetic pack slot:
/// Rare 250, Epic 150, Legendary 45, Mythic 5, so Common is 550.
pub const COSMETIC_TIER_WEIGHTS: TierWeights = TierWeights {
    rare: 250,
    epic: 150,
    legendary: 45,
    mythic: 5,
};
// SPEC §14.3, R1339000: set weights past the total leave the fallback nothing to take.
const _: () = assert!(CARD_TIER_WEIGHTS.set_total() <= TIER_WEIGHT_TOTAL);
const _: () = assert!(COSMETIC_TIER_WEIGHTS.set_total() <= TIER_WEIGHT_TOTAL);
/// SPEC §14.3, R1339000: the card and cosmetic pack slot floored at a tier, the first.
pub const PACK_FLOORED_SLOT: usize = 0;
/// SPEC §14.3, R1339000: the floor of a card pack's floored slot: a Common becomes Rare (Rare 900, Epic 70,
/// Legendary 20, Mythic 10).
pub const PACK_FLOOR_RARITY: PrintedRarity = PrintedRarity::Rare;
/// SPEC §14.6, R1339000: the floor of a cosmetic pack's floored slot: a Common or Rare becomes Epic (Epic
/// 950, Legendary 45, Mythic 5).
pub const COSMETIC_PACK_FLOOR_RARITY: CosmeticRarity = CosmeticRarity::Epic;
/// SPEC §14.3, R1661001, R1953000: a duplicate's global cosmetic roll (2%): with an account cosmetic left
/// unowned, one draw below `TIER_WEIGHT_TOTAL`; below this it drops an account cosmetic in place of the
/// per-card one.
pub const GLOBAL_COSMETIC_ROLL_WEIGHT: u32 = 20;
// SPEC §14.3, R1661001: the hit is a share of the same total, so it cannot pass it.
const _: () = assert!(GLOBAL_COSMETIC_ROLL_WEIGHT <= TIER_WEIGHT_TOTAL);
/// SPEC §14.3, §14.6, R3015003: an out-of-order pull. Where a duplicate's per-card cosmetic or a cosmetic
/// pack slot finds a level past the next one open at its tier, it first draws one integer below
/// `TIER_WEIGHT_TOTAL`; below this (4%) it grants that level and every level under it in its variant, else
/// the next level. A skip is open far less often than a next level, so this keeps it far rarer.
pub const LEVEL_SKIP_WEIGHT: u32 = 40;
// R3015003: the skip is a share of the same total, so it cannot pass it.
const _: () = assert!(LEVEL_SKIP_WEIGHT <= TIER_WEIGHT_TOTAL);
/// SPEC §14.3, R3015003: the most out-of-order pulls a seeded simulation of duplicates on one card may
/// count, in percent of its in-order pulls.
pub const LEVEL_SKIP_MAX_PERCENT_OF_IN_ORDER: u32 = 10;
/// SPEC §14.2, §14.3, R1661000, R1661001: the rarity every account cosmetic but its kind's default is at
/// least, and the floor of the global roll's tier (a Common or Rare becomes Epic: Epic 950, Legendary 45,
/// Mythic 5).
pub const GLOBAL_COSMETIC_FLOOR_RARITY: CosmeticRarity = CosmeticRarity::Epic;
/// SPEC §14.2, R2725001, R3015000: the fewest cards each level of each variant is offered on across the
/// shipped sets (the registry's check holds every one to it), and each retired augment's offer.
pub const VERSION_OFFER_MIN_CARDS: usize = 20;
/// SPEC §14.2, R2725001, R3015000: the fewest cards of each shipped set each level of each variant is
/// offered on.
pub const VERSION_OFFER_MIN_PER_SET: usize = 2;
/// SPEC §14.2, R3017001: the fewest variants besides the Default every non-token card is offered, Legacy
/// included: the three pairs each offer every card one of their two.
pub const VARIANT_MIN_PER_CARD: usize = 3;
/// SPEC §14.2, R2949001: what an offer clause's sample percent is out of: a card is in the sample when its
/// seeded hash, modulo this, falls below the percent.
pub const OFFER_SAMPLE_PERCENT_SCALE: u32 = 100;
/// SPEC §14.4: the longest an account waits for an Epic: of any 10 card packs in a row, at least one holds
/// one (#1333: 10/20/30, pity never exceeds 30). Pity sits on top of `CARD_TIER_WEIGHTS` and tunes nothing:
/// it only forces a tier on the pack a counter would reach its threshold in (R1339001).
pub const PITY_EPIC_PACKS: usize = 10;
/// SPEC §14.4: the longest an account waits for a Legendary: of any 20 card packs in a row, at least one
/// holds one.
pub const PITY_LEGENDARY_PACKS: usize = 20;
/// SPEC §14.4: the longest an account waits for a Mythic: of any 30 card packs in a row, at least one holds
/// one; the longest wait of all, as SPEC §14.4 requires.
pub const PITY_MYTHIC_PACKS: usize = 30;
/// SPEC §14.5, R1953000, R1999000: the points that fill the card token bar. A card pack's
/// slots add about 8.65 points under `CARD_TIER_WEIGHTS` (four slots at 1.61, the floored one at 2.21,
/// before pity), so the bar fills about once every `CARD_TOKEN_BAR_TARGET_PACKS` packs (`economy/math.rs`).
/// The cosmetic token bar sizes each cycle step itself (`CosmeticTokenStep::bar_size`, R2728000).
pub const CARD_TOKEN_BAR_SIZE: i64 = 200;
/// SPEC §14.5, R2728000: the points the cosmetic token bar takes to pay a Rare cosmetic token,
/// about once every `COSMETIC_TOKEN_BAR_TARGET_PACKS_RARE` packs.
pub const COSMETIC_TOKEN_BAR_SIZE_RARE: i64 = 50;
/// SPEC §14.5, R2728000: the points to pay an Epic cosmetic token, about once every
/// `COSMETIC_TOKEN_BAR_TARGET_PACKS_EPIC` packs.
pub const COSMETIC_TOKEN_BAR_SIZE_EPIC: i64 = 75;
/// SPEC §14.5, R2728000: the points to pay a Legendary cosmetic token, about once every
/// `COSMETIC_TOKEN_BAR_TARGET_PACKS_LEGENDARY` packs.
pub const COSMETIC_TOKEN_BAR_SIZE_LEGENDARY: i64 = 100;
/// SPEC §14.5, R2728000: the points to pay a cosmetic pack, about once every
/// `COSMETIC_TOKEN_BAR_TARGET_PACKS_PACK` packs.
pub const COSMETIC_TOKEN_BAR_SIZE_PACK: i64 = 100;
// SPEC §14.5, R2728000: a step of no points would pay for ever (`economy::tokens::settle_cosmetic_bar`).
const _: () = assert!(
    COSMETIC_TOKEN_BAR_SIZE_RARE > 0
        && COSMETIC_TOKEN_BAR_SIZE_EPIC > 0
        && COSMETIC_TOKEN_BAR_SIZE_LEGENDARY > 0
        && COSMETIC_TOKEN_BAR_SIZE_PACK > 0
);
/// SPEC §14.5, R1953000, R1999000: the points each opened slot of a card pack adds to each token bar,
/// whatever it grants, by the card rarity it rolled, pity's force included.
pub const TOKEN_BAR_POINTS_BY_CARD_RARITY: RarityPoints = RarityPoints {
    common: 1,
    rare: 2,
    epic: 3,
    legendary: 5,
    mythic: 10,
};
/// SPEC §14.5, §14.6, R1306001, R1953000, R1999000: the points each opened slot of a cosmetic pack adds to
/// each token bar, by the cosmetic rarity it rolled, not the one it fell to, as a card's.
pub const TOKEN_BAR_POINTS_BY_COSMETIC_RARITY: RarityPoints = RarityPoints {
    common: 1,
    rare: 2,
    epic: 3,
    legendary: 5,
    mythic: 10,
};
/// SPEC §14.5: the card packs the card token bar takes to fill, on average (`CARD_TOKEN_BAR_SIZE`
/// over the mean points of a pack, rounded, held by `economy/math.rs`).
pub const CARD_TOKEN_BAR_TARGET_PACKS: usize = 23;
/// SPEC §14.5, R2728000: the card packs the cosmetic token bar takes to pay its Rare step, on average
/// (`COSMETIC_TOKEN_BAR_SIZE_RARE` over a pack's mean points, rounded, held by `economy/math.rs`).
pub const COSMETIC_TOKEN_BAR_TARGET_PACKS_RARE: usize = 6;
/// SPEC §14.5, R2728000: the card packs the cosmetic token bar takes to pay its Epic step, on average.
pub const COSMETIC_TOKEN_BAR_TARGET_PACKS_EPIC: usize = 9;
/// SPEC §14.5, R2728000: the card packs the cosmetic token bar takes to pay its Legendary step, on average.
pub const COSMETIC_TOKEN_BAR_TARGET_PACKS_LEGENDARY: usize = 12;
/// SPEC §14.5, R2728000: the card packs the cosmetic token bar takes to pay its cosmetic pack step, on
/// average.
pub const COSMETIC_TOKEN_BAR_TARGET_PACKS_PACK: usize = 12;
/// SPEC §14.5, R2728000: the steps the cosmetic token bar pays, in order, each at its own size
/// (`CosmeticTokenStep::bar_size`).
pub const COSMETIC_TOKEN_CYCLE: [CosmeticTokenStep; 6] = [
    CosmeticTokenStep::Rare,
    CosmeticTokenStep::Epic,
    CosmeticTokenStep::Legendary,
    CosmeticTokenStep::Rare,
    CosmeticTokenStep::Epic,
    CosmeticTokenStep::CosmeticPack,
];
/// SPEC §14.6: a cosmetic pack's slots, each rolling `COSMETIC_TIER_WEIGHTS`, the floored one at
/// `COSMETIC_PACK_FLOOR_RARITY` (R1339000).
pub const COSMETIC_PACK_SLOTS: usize = 5;
/// #1306 gives no value: four to one, `PACK_UNOWNED_WEIGHTS` turned around, toward owned cards.
pub const COSMETIC_PACK_CARD_WEIGHTS: PackUnownedWeights = PackUnownedWeights {
    owned: 4.0,
    unowned: 1.0,
};
/// SPEC §14.6: the cosmetic packs that fill the Chase Shard bar. A chase also drops when a
/// duplicate's roll or a cosmetic pack slot lands on Legendary or Mythic (R1333000), so no constant holds
/// a separate chase rate.
pub const CHASE_SHARD_PACKS: i64 = 10;
/// The shape of `COSMETIC_PRICES_JLORE` (SPEC §14.6, R10042001): the Jlore a cosmetic sold by name costs, by its
/// own rarity. No account cosmetic but a kind's default is below Epic (R1661000), so no lower rarity has one.
#[derive(Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CosmeticPrices {
    pub epic: i64,
    pub legendary: i64,
    pub mythic: i64,
}
/// SPEC §14.6, R10042001: what the Shop's featured section asks for a cosmetic: 40, 80 and 160 ladder games at
/// an even win rate.
pub const COSMETIC_PRICES_JLORE: CosmeticPrices = CosmeticPrices {
    epic: 600,
    legendary: 1200,
    mythic: 2400,
};
/// SPEC §14.6, R10042001: how many UTC days the featured section stands before every item changes.
pub const FEATURED_PERIOD_DAYS: i64 = 2;
/// SPEC §14.6, R10042002: what a cosmetic costs inside a bundle, in percent of its price by name.
pub const BUNDLE_PRICE_PERCENT: i64 = 70;
const _: () = assert!(FEATURED_PERIOD_DAYS > 0 && BUNDLE_PRICE_PERCENT > 0 && BUNDLE_PRICE_PERCENT < 100);
/// SPEC §14.7: the XP step of the level curve: going from level n to the next costs this times n, uncapped,
/// so level 10 is at 4,500 XP and level 100 at 495,000 XP.
pub const SET_TRACK_XP_PER_LEVEL: i32 = 100;

// ---------------------------------------------------------------------------------------------
// What a finished game pays and how a quest moves (SPEC §14.7 to §14.9): Jlore and XP rates,
// the daily cap, the set tracks' levels and the quest rhythm, decided in `economy::rewards` and
// `economy::quests`. The server re-exports every one.
// ---------------------------------------------------------------------------------------------

/// SPEC §14.7: the levels of a set track, whose curve costs 495,000 XP (`total_xp_for_level`
/// in `crates/shared/src/economy/math.rs`), a set's lifetime of play.
pub const SET_TRACK_LEVELS: u32 = 100;
/// SPEC §14.7: the newest track's level that unlocks the older ones.
pub const SET_TRACK_UNLOCK_LEVEL: u32 = 10;
/// §14.7: the level a set track starts at, with no XP (migration 0045's `set_tracks.level` default).
pub const SET_TRACK_FIRST_LEVEL: i64 = 1;
/// SPEC §14.15, R3335001: the Fleet track's levels, each paying one Stinkyscape cosmetic, the last the
/// hull.
pub const FLEET_TRACK_LEVELS: u32 = 30;
/// SPEC §17.15, R8366003: the Puzzle Hall of Fame puzzles solved that each pay a card back.
pub const HALL_OF_FAME_REWARD_SOLVES: [u32; 2] = [10, 20];
/// SPEC §14.15, R3335001: the XP each Fleet track level costs, the same at every level.
pub const FLEET_TRACK_XP_PER_LEVEL: i32 = 500;
/// SPEC §14.15, R3335001: the Fleet XP a recorded game pays per Stinkyscape card of the player's deck played.
pub const FLEET_TRACK_XP_PER_STINKYSCAPE_PLAY: i32 = 10;
/// SPEC §14.15, R3335001: the Fleet XP a recorded game pays for each Starship Piece the player fused.
pub const FLEET_TRACK_XP_PER_PIECE_FUSED: i32 = 15;
/// SPEC §14.15, R3335001: the Fleet XP a recorded game pays for each Starship the player launched.
pub const FLEET_TRACK_XP_PER_LAUNCH: i32 = 50;
/// SPEC §14.15, R3335001: the Fleet XP a recorded game's win pays when the deck held `FLEET_TRACK_DECK_SHARE`
/// Stinkyscape cards or more.
pub const FLEET_TRACK_XP_STINKYSCAPE_WIN: i32 = 50;
/// SPEC §14.15, R3335001: the share of a deck that must be Stinkyscape cards for a win to pay
/// `FLEET_TRACK_XP_STINKYSCAPE_WIN`.
pub const FLEET_TRACK_DECK_SHARE: f64 = 0.5;
/// SPEC §14.15, R3335001: the most Fleet XP one UTC day's games pay, so the track is no grind.
pub const FLEET_TRACK_XP_DAILY_MAX: i64 = 1500;
/// SPEC §14.15, R3335001: how many of the Fleet track's next rewards `GET /api/tracks` names.
pub const FLEET_TRACK_NEXT_REWARDS_SHOWN: usize = 3;
/// SPEC §14.8: the Jlore a ladder game pays its winner.
pub const JLORE_LADDER_WIN: i32 = 20;
/// SPEC §14.8: the Jlore a ladder game pays its loser, so losing still moves the wallet.
pub const JLORE_LADDER_LOSS: i32 = 10;
/// SPEC §14.8: the Jlore a practice game pays for a win: the browser runs it, the server
/// checks the log.
pub const JLORE_PRACTICE_WIN: i32 = 10;
/// SPEC §14.8: the Jlore a practice game pays for a loss.
pub const JLORE_PRACTICE_LOSS: i32 = 5;
/// SPEC §14.8, R1502000: the Jlore an unranked game pays its winner, at the ladder's rate.
pub const JLORE_UNRANKED_WIN: i32 = 20;
/// SPEC §14.8, R1502000: the Jlore an unranked game pays its loser, at the ladder's rate.
pub const JLORE_UNRANKED_LOSS: i32 = 10;
/// SPEC §14.8, R10640000: a game against a visitor that a concede or a disconnect ends before this turn, both
/// players' counted, pays nothing. The shortest of 40 self-play games played out ran 8 turns (the median 15), so
/// a game left before it is shorter than any of them.
pub const VISITOR_GAME_PAYS_FROM_TURN: i64 = 8;
/// SPEC §14.8, R1502000: the Jlore a Conquest series game pays its winner, at the ladder's rate.
pub const JLORE_CONQUEST_WIN: i32 = 20;
/// SPEC §14.8, R1502000: the Jlore a Conquest series game pays its loser, at the ladder's rate.
pub const JLORE_CONQUEST_LOSS: i32 = 10;
/// SPEC §14.8, R1502000: the Jlore a co-op game pays each person of a winning team, at practice's rate (the
/// team plays the AI).
pub const JLORE_COOP_WIN: i32 = 10;
/// SPEC §14.8, R1502000: the Jlore a co-op game pays each person of a team that did not win, at
/// practice's rate.
pub const JLORE_COOP_LOSS: i32 = 5;
/// SPEC §14.8, R1483000, R1502000: the most Jlore an account's games pay in one UTC day, every mode
/// together, as Hearthstone caps game gold (quest and track Jlore are not counted nor stopped). The
/// owner's number: well above a real day's play, far below a loop of conceded practice games.
pub const JLORE_GAMES_DAILY_CAP: i64 = 2000;
/// SPEC §14.8: the XP of a game per action the player took, a proxy for time played: over R1333001's games
/// 20, 600 and 2,000 average 999.75 XP a ladder game, `XP_LADDER_TARGET_MEAN`'s 1,000.
pub const XP_PER_ACTION: i32 = 20;
/// SPEC §14.8: the XP more a win pays, #1333's big bonus (R1333001).
pub const XP_WIN_BONUS: i32 = 600;
/// SPEC §14.8: the most XP a game pays, so empty actions cannot farm it: twice `XP_LADDER_TARGET_MEAN`
/// (R1333001).
pub const XP_GAME_CAP: i32 = 2000;
/// SPEC §14.8: a practice game's share of the XP the same game earns on the ladder.
pub const XP_PRACTICE_SCALE: f64 = 0.5;
/// SPEC §14.8, R1502000: a co-op game's share of the XP the same moves earn on the ladder, as practice's.
pub const XP_COOP_SCALE: f64 = 0.5;
/// SPEC §14.8, R9259002: the XP of a ranked Battlegrounds game per round its person played. A seat lives 11.1 rounds
/// on average (#9969), so a game pays about `XP_LADDER_TARGET_MEAN`.
pub const XP_PER_BATTLEGROUNDS_ROUND: i32 = 90;
/// SPEC §14.8: the XP a ladder game averages, over R1333001's measured games.
pub const XP_LADDER_TARGET_MEAN: i32 = 1000;
/// SPEC §14.9: how often a quest arrives while fewer than `QUEST_MAX_HELD` are held, in hours.
pub const QUEST_INTERVAL_HOURS: i64 = 5;
/// SPEC §14.9: how many quests an account holds at most: a player away a day finds three.
pub const QUEST_MAX_HELD: usize = 3;
/// SPEC §14.9: the least Jlore a quest pays (#1333: 50 to 100), half a pack to a pack.
pub const QUEST_JLORE_MIN: i32 = 50;
/// SPEC §14.9: the most Jlore a quest pays, for the hardest goals.
pub const QUEST_JLORE_MAX: i32 = 100;
/// SPEC §14.9: the XP of each Jlore a quest pays, so a quest's XP weighs like a few games'.
pub const QUEST_XP_PER_JLORE: i32 = 50;
/// SPEC §14.9, R2210000: how many held quests an account may replace in one UTC day, each for a quest
/// drawn as an arrival is (Hearthstone's daily reroll).
pub const QUEST_REPLACES_PER_DAY: i64 = 1;

// ---------------------------------------------------------------------------------------------
// The practice session's numbers: what its host bounds a move and a hint by, and how many finished
// games it keeps. `crates/wasm/core`'s `constants` carries them, so the web's practice worker and a Roblox
// server read them and none restates one.
// ---------------------------------------------------------------------------------------------

/// Wall-clock safety cap for one decision of the practice AI (`AiOptions.should_stop`): 3 s since the budget
/// doubled (R2575000). The machine puts it in the `decide` ask (`AiAsk`) and a host with a clock holds the
/// search to it; the node budget stays the real bound (R2560000).
pub const PRACTICE_AI_CLOCK_MS: i64 = 3000;
/// R2102000: wall-clock cap for the lethal hint's check, which every snapshot of the human's turn waits
/// for: a check running past it gives no hint. Put in the `lethal` ask (`LethalAsk`).
pub const PRACTICE_LETHAL_HINT_CLOCK_MS: i64 = 300;
/// R768: the finished free games a device keeps for replay, the newest of them.
pub const PRACTICE_REPLAYS_KEPT: u32 = 10;

// ---------------------------------------------------------------------------------------------
// Daily games (SPEC §9.13): a move every 1, 3, 7 or 14 days, the daily clock's and the notification
// decision's numbers. `crates/wasm/core`'s `constants` carries them (the web's Daily screen reads them);
// the server re-exports the ones its code names.
// ---------------------------------------------------------------------------------------------

/// Unit conversion: the milliseconds of an hour, which the reminder, the email gap and the urgent colour
/// are counted in.
pub const MS_PER_HOUR: i64 = 3_600_000;
/// §9.13: the times per move a daily game may be played at, in days, shortest first. The clock is per
/// move: each time the move passes to a player they get the whole time again (R3727001).
pub const DAILY_TIME_PER_MOVE_DAYS: [i32; 4] = [1, 3, 7, 14];
/// §9.13: how long a daily challenge waits for its friend to accept or decline, in days.
pub const DAILY_CHALLENGE_TTL_DAYS: i64 = 7;
/// §9.13: how long a seek in the daily queue waits for an opponent, in days.
pub const DAILY_SEEK_TTL_DAYS: i64 = 7;
/// §9.13, R3727004: the most daily games, open seeks and sent challenges an account holds together.
pub const DAILY_MAX_ACTIVE_GAMES: i32 = 20;
/// §9.13: how long before a move's deadline the reminder goes out, in hours, if the move is still owed.
pub const DAILY_REMINDER_HOURS: i64 = 12;
/// §9.13, §9.8: the least time between two emails to one account, in hours; each lists every waiting game.
pub const DAILY_EMAIL_MIN_GAP_HOURS: i64 = 6;
/// §9.13: under this many hours left, the Daily screen shows a move's time in the urgent colour.
pub const DAILY_URGENT_HOURS: i64 = 12;
/// §9.13: how many finished daily games the Daily screen lists, the newest of them.
pub const DAILY_RECENT_FINISHED: i32 = 10;

/// SPEC §6.1 R4747000: the one fixed display order of a card's keyword line, in three tiers: economy, then
/// powerful effects and drawbacks, then combat. Tribute X and Echo X are not keywords (they share the line,
/// R366) and are placed by the text sort as items 1 and 2; Evolve never prints as a bare word and the
/// retired Immune to tribal tag based hate is left out, so neither is listed. The only place the order is
/// stated (CLAUDE.md rule 9): the face model sorts by [`keyword_line_rank`], the fused line too, and
/// `crates/cards/tests/cross/card_text.rs` restates it as display names because that pure crate may not
/// depend on this one (CLAUDE.md rule 4).
pub const KEYWORD_LINE_ORDER: &[KeywordKind] = &[
    KeywordKind::Tradable,
    KeywordKind::Disenchant,
    KeywordKind::Flashback,
    KeywordKind::Temporary,
    KeywordKind::Cloaked,
    KeywordKind::Equip,
    KeywordKind::Stack,
    KeywordKind::Flexible,
    KeywordKind::Giga,
    KeywordKind::Wide,
    KeywordKind::TwoManL,
    KeywordKind::TwoManR,
    KeywordKind::Woozy,
    KeywordKind::SpellDamage,
    KeywordKind::Lucky,
    KeywordKind::Unlucky,
    KeywordKind::Indestructible,
    KeywordKind::Immutable,
    KeywordKind::ImmuneToSpells,
    KeywordKind::Untributable,
    KeywordKind::Evasive,
    KeywordKind::CantAttack,
    KeywordKind::CantDefend,
    KeywordKind::Brittle,
    KeywordKind::Fragile,
    KeywordKind::Durability,
    KeywordKind::Crater,
    KeywordKind::Animated,
    KeywordKind::AnimatedOnYourTurn,
    KeywordKind::StarshipPiece,
    KeywordKind::Starship,
    KeywordKind::Charge,
    KeywordKind::Rush,
    KeywordKind::Windfury,
    KeywordKind::Frenzy,
    KeywordKind::Deft,
    KeywordKind::Taunt,
    KeywordKind::Flying,
    KeywordKind::Ranged,
    KeywordKind::FirstStrike,
    KeywordKind::Pierce,
    KeywordKind::Crit,
    KeywordKind::Trample,
    KeywordKind::Cleave,
    KeywordKind::Poisonous,
    KeywordKind::Toxic,
    KeywordKind::Burn,
    KeywordKind::Lifesteal,
    KeywordKind::DivineShield,
    KeywordKind::Armor,
    KeywordKind::Reborn,
];

/// SPEC §6.1 R4747000: `kind`'s place in [`KEYWORD_LINE_ORDER`], lowest first. A kind with no place (Evolve,
/// the retired ones) sorts after every listed kind, in kind order.
pub fn keyword_line_rank(kind: KeywordKind) -> usize {
    KEYWORD_LINE_ORDER
        .iter()
        .position(|listed| *listed == kind)
        .unwrap_or(KEYWORD_LINE_ORDER.len())
}

// ---------------------------------------------------------------------------------------------
// The simulated opponent of a rated Rush battle (SPEC §17.11, R8359000). Its times are strawmen until real
// battles can fit them.
// ---------------------------------------------------------------------------------------------

/// R8359000: how long a ghost takes, at the median, on an Easy puzzle rated as it is, in ms.
pub const GHOST_MEDIAN_MS_EASY: f64 = 20_000.0;
pub const GHOST_MEDIAN_MS_MEDIUM: f64 = 45_000.0;
pub const GHOST_MEDIAN_MS_HARD: f64 = 90_000.0;
/// R8359000: the spread of a ghost's time around its median, the sigma of its logarithm.
pub const GHOST_TIME_SIGMA: f64 = 0.35;
/// R8359000: the least time a ghost takes on a puzzle, in ms: no person answers sooner.
pub const GHOST_MIN_MS: f64 = 3_000.0;
/// R8359000: the rating gap that makes a solve ten times as unlikely in odds, Elo's.
pub const GHOST_SOLVE_SCALE: f64 = 400.0;
/// R8359000: the rating gap that makes a ghost ten times as slow.
pub const GHOST_TIME_SCALE: f64 = 800.0;

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::wire::KEYWORD_KINDS;

    /// SPEC §6.1 R4747000: the order lists every `KeywordKind` except Evolve and the retired ones exactly
    /// once, so a new keyword fails here until it is given a place.
    #[test]
    fn r4747000_the_keyword_line_order_lists_every_live_keyword_kind_once() {
        let retired: Vec<KeywordKind> = KeywordKind::RETIRED.to_vec();
        let mut want: Vec<KeywordKind> = KEYWORD_KINDS
            .iter()
            .copied()
            .filter(|kind| *kind != KeywordKind::Evolve && !retired.contains(kind))
            .collect();
        want.sort();
        want.dedup();
        let mut listed: Vec<KeywordKind> = KEYWORD_LINE_ORDER.to_vec();
        listed.sort();
        listed.dedup();
        assert_eq!(listed, want);
        assert_eq!(
            KEYWORD_LINE_ORDER.len(),
            listed.len(),
            "R4747000: the order lists a kind twice"
        );
    }
}
