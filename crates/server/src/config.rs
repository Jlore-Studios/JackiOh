//! The server half of BUILD §2's constants table (SURFACE
//! §11.1): R79 (match lifecycle defaults) and every other server-side number SPEC §9 requires but does not
//! pin down. Nothing else in `crates/server` hard-codes them (CLAUDE.md rule 9). Engine constants come from
//! `jackioh_engine::config`.
//!
//! `apps/web` reads these through `apps/web/src/wire/serverConfig.ts`, which `tests/export_config.rs`
//! generates from this file (SURFACE §5.1), so they ship to browsers: only public values may live here,
//! never a secret (secrets are environment variables, read by `src/env.rs`).
//!
//! A `SPEC §11 Rnnn` marker is a value §9 leaves open that a ruling records (R104-R112, CLAUDE.md rule 3).
//! Types: durations, epoch-ms quantities and counts compared with store counts `i64`; lengths and
//! collection caps `usize`; game and ladder quantities `i32`; ratings and Glicko numbers `f64`.

use jackioh_engine::wire::{CATALOG_SETS, CodeFormat, SetName};

// ---- Time units: conversions, not configuration ----

/// Milliseconds in a second (`jackioh-shared`'s).
pub use jackioh_shared::config::MS_PER_SECOND;
/// Nanoseconds in a millisecond, for `time::OffsetDateTime`.
pub const NANOS_PER_MS: i128 = 1_000_000;
/// Seconds in a minute.
pub const SECONDS_PER_MINUTE: i64 = 60;

// ---- R79: match lifecycle defaults (SPEC §9.5, BUILD §2: never rename these) ----

// The match host's numbers are `jackioh_shared::config`'s.
pub use jackioh_shared::config::{
    AIM_RELAY_INTERVAL_MS, BOT_MIN_ACTION_GAP_MS, BOT_WRITE_RETRY_MS, DISCONNECT_GRACE_SECONDS,
    MATCH_CEILING_MINUTES, MATCH_SERVER_ACTION_RETRY_MS, MULLIGAN_CLOCK_SECONDS, PROMPT_CLOCK_SECONDS,
    REMATCH_OFFER_TTL_MS, TURN_CLOCK_ROUNDS_PER_STEP, TURN_CLOCK_STEP_SECONDS,
};

// The ladder bots' numbers are `jackioh_shared::config`'s.
pub use jackioh_shared::config::{
    AI_EMOTE,
    AI_PERSONAS,
    AiEmoteConfig,
    BOT_ACCOUNT_AGE_MAX_DAYS,
    BOT_ACCOUNT_AGE_MIN_DAYS,
    BOT_ACTIVE_HOURS_MAX,
    BOT_ACTIVE_HOURS_MIN,
    BOT_AIM_LEAD_MAX_MS,
    BOT_AIM_LEAD_MIN_MS,
    BOT_CALIBRATION_GENERATION,
    BOT_CLOCK_MARGIN_MS,
    BOT_CONCEDE_FIT,
    // The bots' cosmetics (R1834005, R1834006).
    BOT_COSMETIC_AGE_BUCKETS_DAYS,
    BOT_COSMETIC_FIT_MIN_SAMPLES,
    BOT_COSMETIC_FITS,
    BOT_COSMETIC_MIN_AGE_DAYS,
    BOT_COSMETIC_MIN_OWNERS,
    BOT_COSMETIC_PRIOR,
    BOT_COSMETIC_PRIOR_CARDS_PER_DECK,
    BOT_COSMETIC_PRIOR_DEFAULT_SHARE,
    BOT_COSMETIC_PRIOR_FULL_ART_WEAR,
    BOT_COSMETIC_PRIOR_OWNERSHIP,
    BOT_COSMETIC_PRIOR_PER_CARD_SHARE,
    BOT_COSMETIC_REDRAW_DAYS,
    BOT_COSMETIC_SLOT_CHANGE_SHARE,
    BOT_DECISION_DEADLINE_MS,
    BOT_DECK_DRAW_ATTEMPTS,
    BOT_DECKS_MAX,
    BOT_DECKS_MIN,
    BOT_DEFAULT_USERNAME_SHARE,
    BOT_DRAW_ANSWER_FIT,
    BOT_DRAW_OFFER,
    BOT_EMOTE_DELAY_FIT,
    BOT_EMOTE_REPLY_DELAY_FIT,
    BOT_FALLBACK_MAX_SECONDS,
    BOT_FALLBACK_MIN_SECONDS,
    BOT_GRIND_ACTIVE_HOURS,
    BOT_GRIND_GAP,
    BOT_GRIND_HYSTERESIS,
    BOT_GRIND_REFERENCE_RANK,
    BOT_GRINDERS,
    BOT_HOURS_PER_DAY,
    BOT_MID_STRENGTH_BUDGET,
    BOT_NAME_BIRTH_YEAR_MAX,
    BOT_NAME_BIRTH_YEAR_MIN,
    BOT_NAME_CHINESE_NUMBERS,
    BOT_NAME_CHINESE_YEAR_SHARE,
    BOT_NAME_COMPOUND_LETTERS,
    BOT_NAME_DRAW_ATTEMPTS,
    BOT_NAME_FILLER_NUMBER_SHARE,
    BOT_NAME_FILLER_NUMBERS,
    BOT_NAME_LUIS_SHARE,
    BOT_NAME_SHAPES_CHINESE_HAN,
    BOT_NAME_SHAPES_CHINESE_PINYIN,
    BOT_NAME_SHAPES_CRUDE,
    BOT_NAME_SHAPES_EDGY,
    BOT_NAME_SHAPES_GAMER,
    BOT_NAME_SHAPES_GIVEN,
    BOT_NAME_SHAPES_NONSENSE,
    BOT_NAME_SHAPES_PLAIN,
    BOT_NAME_SHAPES_POLITICS,
    BOT_NAME_SHAPES_REFERENCE,
    BOT_NAME_SHARE_ANIME,
    BOT_NAME_SHARE_CHINESE_HAN,
    BOT_NAME_SHARE_CHINESE_PINYIN,
    BOT_NAME_SHARE_CRUDE,
    BOT_NAME_SHARE_EDGY,
    BOT_NAME_SHARE_GAMER,
    BOT_NAME_SHARE_GIVEN,
    BOT_NAME_SHARE_NONSENSE,
    BOT_NAME_SHARE_OTHER_REFS,
    BOT_NAME_SHARE_PLAIN,
    BOT_NAME_SHARE_POLITICS,
    BOT_NAME_STRETCH_MAX,
    BOT_NAME_STRETCH_MIN,
    BOT_NAME_SYLLABLES_MAX,
    BOT_NAME_SYLLABLES_MIN,
    BOT_NAME_TWO_DIGIT_MAX,
    BOT_NAME_TWO_DIGIT_MIN,
    BOT_NAME_YEAR_SHARE,
    BOT_PERSONA_WEIGHTS,
    BOT_PICK_DELAY_MAX_MS,
    BOT_PICK_DELAY_MIN_MS,
    BOT_PICK_RULE_SHARE,
    BOT_POOL_ACTIVE_WINDOW_DAYS,
    BOT_POOL_MAX,
    BOT_POOL_MIN,
    BOT_POOL_PER_WEEKLY_ACTIVE,
    BOT_RECENT_OPPONENTS,
    BOT_REMATCH_DELAY_MAX_MS,
    BOT_REMATCH_DELAY_MIN_MS,
    BOT_REMATCH_FIT,
    BOT_REMATCH_LINGER_MAX_MS,
    BOT_REMATCH_LINGER_MIN_MS,
    BOT_SEED_RATINGS,
    BOT_SPEED_MAX,
    BOT_SPEED_MIN,
    BOT_STRENGTHS,
    BOT_THINK_MAX_MS,
    BOT_THINK_MIN_MS,
    BOT_THINK_PRIOR_FIRST_MU,
    BOT_THINK_PRIOR_FIRST_SIGMA,
    BOT_THINK_PRIOR_LATER_MU,
    BOT_THINK_PRIOR_LATER_SIGMA,
    BOT_THINK_PRIOR_LN_LEGAL_MEAN,
    BOT_THINK_PRIORS,
    BOT_TIMEOUT_FIT,
    BOT_VS_BOT_MIN_GAP_SECONDS,
    BotNameShape,
    BotStrength,
    CARD_STATS_MIN_SAMPLE,
    ConcedeFit,
    CosmeticFit,
    CosmeticOwnership,
    CosmeticWear,
    DrawAnswerFit,
    DrawOfferRule,
    EMOTE_REPLY_KEYS,
    EMOTE_TRIGGERS,
    EmoteDelayFit,
    EmoteReplyKey,
    EmoteTrigger,
    MAX_FAIR_GAP,
    MS_PER_DAY,
    PERSONA_DEAL_STEPS,
    PERSONA_NAMES,
    PersonaCaps,
    PersonaName,
    PersonaRow,
    PersonaSpec,
    PersonaWeights,
    RematchFit,
    SKILL_ELO_ANCHOR,
    SKILL_ELO_TABLE,
    ScalarFit,
    THINK_COMPLEXITY_SLOPE,
    THINK_LETHAL_SHIFT,
    THINK_TIME_FITS,
    ThinkTimeFit,
    ThinkTimePrior,
    TimeoutFit,
    expected_elo_for_skill,
    persona_spec,
};

/// R79, §9.5: room codes are 6 characters from the invite-code alphabet.
pub const ROOM_CODE_LENGTH: usize = 6;
/// R79, §9.5 (research C §10): how long an unjoined room stays open, in seconds (fifteen minutes).
pub const ROOM_CODE_TTL_SECONDS: i64 = 15 * 60;
/// SPEC §11 R149: bounded retries against the codes in use; eight is far more than a 30-bit space (R104)
/// needs against the codes R110 has not released.
pub const ROOM_CODE_MINT_ATTEMPTS: usize = 8;
/// R890000, §9.5: how many unclaimed unexpired rooms one host may hold open; `create` refuses a fourth
/// with 409. Three bounds how far a host's rooms amplify a seat race. Advisory: the seat compare-and-set
/// is what stops a double seat.
pub const MAX_OPEN_ROOMS_PER_HOST: i64 = 3;
/// R3730002: a private lobby's countdown from Start to its board, in seconds; the game starts at once.
pub const LOBBY_START_COUNTDOWN_SECONDS: i64 = 3;
/// R6658000: how many passes `lobby::load` runs when the read-time drop's compare-and-set loses:
/// the read and one more, as R4072000's catalog move reads once more. Server-only: the client
/// never reads it.
pub const LOBBY_READ_ATTEMPTS: usize = 2;

// ---- The code alphabet (§9.4, §9.5) ----

// §9.4: invite codes are 16 characters (80 bits) from a 32-symbol alphabet without 0/O/1/I/l, formatted
// XXXX-XXXX-XXXX-XXXX; §9.5 (R79): room codes are 6 of the same. R104: the only 32-symbol set matching
// §9.4's exclusions; uppercase-only, so a typed code is upper-cased.
pub const CODE_ALPHABET: &str = "23456789ABCDEFGHJKLMNPQRSTUVWXYZ";

/// §9.4: invite codes are 16 characters (80 bits over `CODE_ALPHABET`).
pub const INVITE_CODE_LENGTH: usize = 16;
/// §9.4: invite codes are formatted in groups of 4.
pub const INVITE_CODE_GROUP_SIZE: usize = 4;
/// §9.4: the separator between groups.
pub const INVITE_CODE_SEPARATOR: &str = "-";

// ---- How a typed code is read (R191); the client's sign-in numbers (R192, R194) ----

// PUBLIC VALUES ONLY. `apps/web` reads this file's generated copy, so everything in it ships to browsers.
// Never add a secret here: secrets live in the environment (`src/env.rs`), which the web never reads.

/// R191: raw code input longer than this is malformed without being read, bounding a redemption's work:
/// four times an invite code, room for any spacing.
pub const CODE_INPUT_MAX_LENGTH: usize = 64;

/// R191: the shape `read_code_input` (`jackioh_engine::wire::codes`) reads an invite code with.
pub const INVITE_CODE_FORMAT: CodeFormat = CodeFormat {
    alphabet: CODE_ALPHABET,
    length: INVITE_CODE_LENGTH,
    group_size: INVITE_CODE_GROUP_SIZE,
    separator: INVITE_CODE_SEPARATOR,
    max_input_length: CODE_INPUT_MAX_LENGTH,
};

/// R191, R79: a room code is one group of `ROOM_CODE_LENGTH` from the same alphabet.
pub const ROOM_CODE_FORMAT: CodeFormat = CodeFormat {
    alphabet: CODE_ALPHABET,
    length: ROOM_CODE_LENGTH,
    group_size: ROOM_CODE_LENGTH,
    separator: INVITE_CODE_SEPARATOR,
    max_input_length: CODE_INPUT_MAX_LENGTH,
};

/// R4669000: the two-step code's alphabet, all ten digits (R104's leaves out `0` and `1`).
pub const TOTP_CODE_ALPHABET: &str = "0123456789";
/// R4669000: a two-step code is 6 digits long.
pub const TOTP_CODE_LENGTH: usize = 6;
/// R4669000: a two-step code is drawn as six boxes, one digit per box.
pub const TOTP_CODE_GROUP_SIZE: usize = 1;
/// R4669000: no separator between the boxes.
pub const TOTP_CODE_SEPARATOR: &str = "";

/// R4669000: the shape `CodeField` draws a two-step code with.
pub const TOTP_CODE_FORMAT: CodeFormat = CodeFormat {
    alphabet: TOTP_CODE_ALPHABET,
    length: TOTP_CODE_LENGTH,
    group_size: TOTP_CODE_GROUP_SIZE,
    separator: TOTP_CODE_SEPARATOR,
    max_input_length: CODE_INPUT_MAX_LENGTH,
};

/// R190: how many `X-Forwarded-For` entries, from the right, the deployment's own proxies wrote, when
/// `TRUSTED_PROXY_HOPS` does not say. Zero: with no proxy in front the header is the caller's, and
/// trusting it would let a caller pick its own per-IP bucket.
pub const DEFAULT_TRUSTED_PROXY_HOPS: usize = 0;
/// R190: the most hops `TRUSTED_PROXY_HOPS` may name; anything above it is a misconfiguration.
pub const MAX_TRUSTED_PROXY_HOPS: usize = 5;
/// R190: an IPv6 client is counted by its first this-many bits: a /64 key gave a home /56 or a broker's /48
/// 256 (or 65,536) buckets. The price: IPv6 neighbours sharing a /56 share a bucket.
pub const IPV6_RATE_LIMIT_PREFIX_BITS: u32 = 56;

/// The largest request body the API reads, in bytes: every body is small JSON but the account's statistics
/// copy (R1142000), so `PLAYER_STATS_BYTES_MAX`; past it a body is refused unparsed.
pub const API_MAX_BODY_BYTES: usize = PLAYER_STATS_BYTES_MAX;

/// The client's sign-up check: twelve characters, not Supabase Auth's six, which fall to guessing and
/// credential stuffing. Set the provider's minimum to the same (Supabase dashboard: Authentication >
/// Providers > Email), or a client that skips this check gets a shorter one through.
pub const AUTH_PASSWORD_MIN_LENGTH: usize = 12;
/// The auth provider's bcrypt limit, in UTF-8 BYTES.
pub const AUTH_PASSWORD_MAX_LENGTH: usize = 72;
/// R192: the provider's per-address email interval, which the resend button waits out.
pub const AUTH_EMAIL_RESEND_COOLDOWN_SECONDS: i64 = 60;
/// R193: how long this browser remembers the address it signed up or asked a reset with, to match an
/// emailed link; the provider's links last at most a day.
pub const AUTH_PENDING_ADDRESS_TTL_SECONDS: i64 = 86_400;
/// R194: a session this close to expiring is renewed before it is used.
pub const AUTH_SESSION_REFRESH_MARGIN_SECONDS: i64 = 60;
/// R194: an open screen's token is renewed ahead of expiry at most once per this many seconds, so short-lived
/// tokens cannot set off a renewal loop.
pub const AUTH_SESSION_RENEWAL_FLOOR_SECONDS: i64 = 10;
/// R194: how long sign-out waits to renew an expired session so it can revoke it, before it loads the
/// landing page.
pub const AUTH_SIGN_OUT_WAIT_SECONDS: i64 = 5;
/// R194: how long the API remembers that a token's session is live at the auth provider: a session the
/// provider ended (sign-out, password reset) stops being honored within this many seconds.
pub const AUTH_SESSION_LIVE_CACHE_SECONDS: i64 = 30;
/// R159: §9.4 step 1's "verified email" comes from the auth provider; only a yes is remembered, briefly per
/// user id (`auth.rs`'s `confirmed`). An unreachable provider fails closed. SPEC leaves how brief open.
pub const EMAIL_CONFIRMED_CACHE_TTL_MS: i64 = 30_000;
/// A request to the auth provider unanswered this long is a network failure.
pub const AUTH_PROVIDER_TIMEOUT_SECONDS: i64 = 30;
/// R3209000: how long the API remembers the provider did not answer about one session (R194's check), so
/// an outage costs one wait per window. At most `AUTH_SESSION_LIVE_CACHE_SECONDS`. Server-only.
pub const AUTH_SESSION_OUTAGE_CACHE_SECONDS: i64 = 15;
/// R3209000: how long R194's in-request session check (and tier 3's lookup by token) waits before the
/// provider counts as unreachable. The sign-in grant keeps `AUTH_PROVIDER_TIMEOUT_SECONDS`. Server-only.
pub const AUTH_SESSION_CHECK_TIMEOUT_SECONDS: i64 = 5;
/// R10222008: the longest a start waits for Amplify to take questions again. Amplify counts them over this long.
pub const AMPLIFY_BUSY_WAIT_SECONDS: u64 = 10;
/// R9324000: how long after Amplify last called a session live its player is still known while Amplify does
/// not answer. A session it was never asked about waits for an answer. Server-only.
pub const AUTH_SESSION_OUTAGE_GRACE_SECONDS: i64 = 300;
/// The longest session token Amplify is asked about, several times what one takes. Server-only.
pub const AUTH_SESSION_TOKEN_MAX_LENGTH: usize = 512;
/// R9324004: the domain of the address Amplify holds for a Roblox player, who names none. `.invalid` can
/// never get mail (RFC 2606).
pub const AUTH_PLACEHOLDER_EMAIL_DOMAIN: &str = "roblox.jackioh.invalid";
// ---- The Jlore Studios login (R10222000 to R10222004). Server-only. ----
/// How old a message signed by the login may be, either way of our clock: the login's own limit.
pub const JLORE_SIGNATURE_AGE_SECONDS: i64 = 300;
/// The shortest key the login and we sign with, in bytes: the login's own limit.
pub const JLORE_MESSAGE_KEY_MIN_BYTES: usize = 24;
/// A question the login leaves unanswered this long is a login that is down.
pub const JLORE_TIMEOUT_SECONDS: u64 = 8;
/// R10222007: how long the move waits for Amplify to end one player's sessions, or to count them. Nobody is served
/// meanwhile, and the player moves either way.
pub const JLORE_END_SESSIONS_TIMEOUT_SECONDS: u64 = 5;
/// R10222009: how long a banned player who deleted their account is still known, about five years.
pub const BAN_KEPT_DAYS: i64 = 5 * 365;
/// R9324007: how much of a table goes to Amplify's database at a time. Server-only.
pub const COPY_CHUNK_BYTES: usize = 64 * 1024;
// ---- Authenticator apps on Amplify (R9324002, R9324003). Server-only. ----

/// RFC 6238's usual numbers, which every authenticator app assumes.
pub const SECOND_FACTOR_CODE_DIGITS: usize = 6;
pub const SECOND_FACTOR_CODE_SECONDS: i64 = 30;
/// The 160 bits RFC 4226 recommends.
pub const SECOND_FACTOR_SECRET_BYTES: usize = 20;
/// The name an authenticator app lists the code under.
pub const SECOND_FACTOR_ISSUER: &str = "JackiOh";
/// How many codes one account may try in a window. With three codes good at once, a guesser who already
/// holds a session finds one in about two years on average.
pub const SECOND_FACTOR_TRIES_PER_WINDOW: usize = 5;
pub const SECOND_FACTOR_WINDOW_MS: i64 = 900_000;
/// How long a session's proof lasts before the code is asked for again: 30 days.
pub const SECOND_FACTOR_PROOF_SECONDS: i64 = 2_592_000;
// ---- The sign-in key set (SPEC §9.2, R1144000) ----
// Asymmetric tokens are verified against the project's JWKS, fetched on first use. A failed refetch keeps
// serving the last good set for at most `JWKS_STALE_MAX_MS` past its age, retried at most once per
// `JWKS_COOLDOWN_MS`, so a Supabase blip signs nobody out. A good fetch replaces the set whole, so a
// dropped key is refused at once. Server-only.

/// R1144000: how long a fetched key set is trusted before it is fetched again (jose's default).
pub const JWKS_CACHE_MAX_AGE_MS: i64 = 10 * 60 * 1000;
/// R1144000: a failed refetch, or a key miss on a recent set, is retried at most this often (jose's
/// `cooldownDuration`), so requests share one fetch.
pub const JWKS_COOLDOWN_MS: i64 = 30_000;
/// R1144000: how long the key-set request may take (jose's `timeoutDuration`).
pub const JWKS_FETCH_TIMEOUT_MS: i64 = 5_000;
/// R1144000: how long past `JWKS_CACHE_MAX_AGE_MS` a failed refetch keeps serving the last good set: about
/// one access-token lifetime, so no token outlives its `exp`.
pub const JWKS_STALE_MAX_MS: i64 = 3_600_000;
/// A request to this server unanswered this long is a network failure. Longer than the provider's: the first
/// request after a sleep starts the container, which migrates and reseeds first.
pub const API_REQUEST_TIMEOUT_SECONDS: i64 = 75;
/// How long the gate's "Checking your account…" waits before it offers a way out.
pub const GATE_SLOW_NOTICE_SECONDS: i64 = 5;
/// R192: the code screen rereads `/api/codes/status` when a stated wait runs out, never sooner than this
/// after the last read.
pub const CODE_STATUS_RECHECK_FLOOR_SECONDS: i64 = 1;

// ---- Age screen and terms (SPEC §9.4, R757000, R757001); public ----

/// R757000: the youngest age, in whole years, at which a person may hold an account: 13 meets COPPA; 16
/// if EU players are expected (GDPR art. 8). Each age check records the minimum it was checked against.
pub const MIN_ACCOUNT_AGE_YEARS: i32 = 13;
/// R757000: the earliest birth year the age screen offers and the server accepts.
pub const BIRTH_YEAR_EARLIEST: i32 = 1900;
/// R757001: the version of the Terms and Privacy Policy a player agrees to: the terms' "Last updated" date,
/// then the privacy policy's (`TERMS_LAST_UPDATED` in `terms.tsx`, `PRIVACY_LAST_UPDATED` in `privacy.tsx`,
/// held to it by a web test); a change asks every account to agree again. R970001: a same-day second
/// change adds a letter (`2026-10-15b`).
pub const TERMS_VERSION: &str = "2026-12-31/2026-12-31";

// ---- Redemption rate limits (§9.4) ----

// §9.4 step 2: "reject if this profile made more than 5 attempts in the last hour": `attempts > 5`, never
// `>= 5`. The count is taken before the attempt is logged, so the SEVENTH is the first refused.
pub const CODE_ATTEMPTS_PER_PROFILE_PER_HOUR: i64 = 5;
// §9.4 step 3: "reject if this IP hash made more than 20 failed attempts": `> 20`, not `>= 20`, and a
// redemption that worked never counts (R9578000).
pub const CODE_ATTEMPTS_PER_IP_PER_HOUR: i64 = 20;
/// §9.4: the rolling window both attempt limits above are counted over, in seconds.
pub const CODE_ATTEMPT_WINDOW_SECONDS: i64 = 3600;

// Guessable values (R4008000): codes a caller learns only by being told them. A limit counts distinct
// codes tried, right or wrong, never requests or frames.

/// R4008000: distinct room, co-op room and lobby codes one account may try in `CODE_TRY_WINDOW_SECONDS`;
/// once spent, every code lookup is 429 `rate_limited`.
pub const CODE_TRIES_PER_ACCOUNT_PER_HOUR: usize = 10;
/// R4008000: distinct codes one address (R190) may try across all its accounts in the same window.
pub const CODE_TRIES_PER_ADDRESS_PER_HOUR: usize = 60;
/// R4008000: the window both code limits count over, in seconds.
pub const CODE_TRY_WINDOW_SECONDS: i64 = 3600;
/// R4008000: `CODE_TRY_WINDOW_SECONDS` in milliseconds, the limiters' unit.
pub const CODE_TRY_WINDOW_MS: i64 = CODE_TRY_WINDOW_SECONDS * 1000;

// ---- Retention: how long the server keeps rows nothing reads any more ----
// The privacy policy must state these same periods.

/// Days a `code_attempts` row (profile id, peppered IP hash, time) is kept: far past its limits' window.
pub const CODE_ATTEMPT_RETENTION_DAYS: i64 = 30;
/// Days a finished match's action log is kept. Only a live match is replayed from it; the result row stays.
pub const MATCH_ACTION_RETENTION_DAYS: i64 = 90;
/// R9094000: days a puzzle attempt's log is kept, as a match's is. Then it is emptied and the row stays.
pub const PUZZLE_LOG_RETENTION_DAYS: i64 = MATCH_ACTION_RETENTION_DAYS;
/// R1442: days a finished match's play telemetry (`action_timings`, `emote_events`, `match_signals`) is
/// kept: a year for the think-time fits (`jackioh-server timing-fit`).
pub const PLAY_TELEMETRY_RETENTION_DAYS: i64 = 365;
/// R1044001: days a game record's detail (decklists, hands, draws, plays) is kept. Card figures read the
/// totals it was folded into (R1044000); id, source, mode, patch and time stay, so a second write of the
/// game is still refused.
pub const GAME_RECORD_RAW_RETENTION_DAYS: i64 = 7;
/// R7865001: days a bot token's conduct row of one game (`bot_conduct`) is kept. Every judgement reads only
/// a live token's rows, and no token lives past `BOT_TOKEN_MAX_DAYS`, so none is purged while it is read.
pub const BOT_CONDUCT_RETENTION_DAYS: i64 = BOT_TOKEN_MAX_DAYS;
const _: () = assert!(BOT_CONDUCT_RETENTION_DAYS >= BOT_TOKEN_MAX_DAYS);
/// R7865001: days a bot token's counts of one hour (`bot_hour_counts`) are kept. Only the hour in progress
/// is ever judged (R7860010); a day leaves the hours before it to look at.
pub const BOT_HOUR_COUNTS_RETENTION_DAYS: i64 = 1;
/// How often the retention purge runs; also once at boot, since the container sleeps when idle.
pub const RETENTION_PURGE_INTERVAL_SECONDS: i64 = 3600;
/// R1596000: seconds after a match ended before the retention loop refiles its missing game record, so the
/// result's own filing is never raced.
pub const GAME_RECORD_REFILE_GRACE_SECONDS: i64 = 10 * 60;
/// R1596000: seconds after a match ended during which each retention pass refiles its missing game record;
/// past it, one more try as the purge is about to take its log.
pub const GAME_RECORD_REFILE_WINDOW_SECONDS: i64 = 24 * 60 * 60;

// ---- The background loops' supervisor (`loops.rs`) ----

/// How long `loops::spawn_supervised` waits after a loop panics or returns before restarting it: a loop
/// that fails at once would hot-loop; five seconds holds it to one alert line per five.
pub const LOOP_RESTART_DELAY_SECONDS: i64 = 5;
/// How long a sweep step must have failed on every pass before `loops::FailingStreak` raises
/// `<step>.failing`; `LOOP_FAILING_ALERT_PASSES` must hold too. Five minutes passes over a database blip.
pub const LOOP_FAILING_ALERT_MS: i64 = 5 * 60 * 1000;
/// How many passes in a row a sweep step must fail before `<step>.failing`, beside `LOOP_FAILING_ALERT_MS`:
/// three keeps one unlucky pass of the hourly purge from a streak.
pub const LOOP_FAILING_ALERT_PASSES: u32 = 3;
/// How many internal errors in a row one route (or socket upgrade) must give before `http::RouteHealth`
/// raises `api.route.failing`; `ROUTE_FAILING_ALERT_MS` must hold too. Five in a row is a broken route.
pub const ROUTE_FAILING_ALERT_COUNT: u32 = 5;
/// How long a route's run of internal errors must last before `api.route.failing`, beside
/// `ROUTE_FAILING_ALERT_COUNT`. A minute, quicker than the loops' `LOOP_FAILING_ALERT_MS`: a player waits.
pub const ROUTE_FAILING_ALERT_MS: i64 = 60 * 1000;

// ---- The probes and the shutdown (`api/health.rs`, `app::serve_until`) ----

/// How long `GET /readyz` waits for the store to answer `select 1` before it answers 503. The pool retries
/// a refused connection until `POOL_ACQUIRE_TIMEOUT_MS`, so a dead database would hold the probe.
pub const READINESS_PROBE_TIMEOUT_MS: i64 = 2_000;
/// How long `app::serve_until`'s drain may run after SIGTERM or Ctrl-C before it stops waiting and exits 0.
/// Under the 30 s between SIGTERM and the kill that the Worker (apps/edge's `RETIRE_WAIT_MS`) and
/// `docker stop -t 30` (`tests/deploy/rehearse.sh`) give.
pub const SHUTDOWN_DRAIN_SECONDS: i64 = 20;
/// How often the drain checks whether every match socket has finished.
pub const SHUTDOWN_SOCKETS_POLL_MS: i64 = 50;

// ---- The Postgres pool (`db/pg.rs`) ----

/// #9580: the pool's connections when `DATABASE_POOL_MAX` is unset or blank; small, as every call is a
/// short transaction.
pub const POOL_MAX_DEFAULT: u32 = 10;
/// #9580: the range `DATABASE_POOL_MAX` may name. The floor leaves requests a connection beside the
/// `SOCIAL_READS_AT_ONCE` reads; the ceiling catches a typo.
pub const POOL_MAX_FLOOR: u32 = 5;
pub const POOL_MAX_CEILING: u32 = 100;
/// #9580: a wait for a pooled connection this long or longer is warned about (`db.pool.waited`), at most
/// once every `POOL_WAIT_WARN_EVERY_MS`.
pub const POOL_WAIT_WARN_MS: i64 = 500;
pub const POOL_WAIT_WARN_EVERY_MS: i64 = 60_000;
/// A pooled connection idle this long is pinged before a request gets it (`pg::pool_options`'s
/// `before_acquire`). Half `POOL_IDLE_TIMEOUT_MS` (10 s), under Supavisor's cut.
pub const POOL_PING_AFTER_IDLE_MS: i64 = 5_000;
/// The connections the pool keeps warm while quiet, so a request after a quiet minute pays no TCP, TLS and
/// Postgres login. The pool still connects lazily. A u32, as sqlx takes it.
pub const POOL_MIN_CONNECTIONS: u32 = 2;
/// How often `pg::heartbeat` pings the warm connections: under `POOL_PING_AFTER_IDLE_MS`, so none is pinged
/// at checkout, and under the idle timeout, which never retires one.
pub const POOL_HEARTBEAT_MS: i64 = 4_000;
/// The pings whose median `pg::round_trip` answers, odd so one of them is it.
pub const POOL_ROUND_TRIP_PINGS: usize = 9;
const _: () = assert!(POOL_MIN_CONNECTIONS <= POOL_MAX_FLOOR);
const _: () = assert!(POOL_MAX_FLOOR <= POOL_MAX_DEFAULT && POOL_MAX_DEFAULT <= POOL_MAX_CEILING);

// ---- Online replays (R768); a page of steps is the engine's `REPLAY_PAGE_STEPS` ----
// PUBLIC: the client reads the list's page and the routes' allowance.

/// How many finished matches one page of `GET /api/replays` lists, newest first.
pub const REPLAY_LIST_PAGE: usize = 10;
/// How far into the future a replays cursor timestamp may reach before it is refused as malformed: a day
/// tolerates any skew between a match's finish and its listing, and a later one is refused before
/// Postgres's `to_timestamp` errors (as chat's cursor is, `CHAT_CURSOR_FUTURE_MAX_MS`).
pub const REPLAY_CURSOR_FUTURE_MAX_MS: i64 = MS_PER_DAY;
/// How many opened replays (each its folded log's checkpoints, R768) the server keeps in memory; the least
/// recently used is dropped.
pub const REPLAY_CACHE_MATCHES: usize = 16;
/// How long an opened replay stays in memory, in seconds.
pub const REPLAY_CACHE_TTL_SECONDS: i64 = 600;
/// Requests per minute per account to the two replay routes together, on top of R109's allowance: opening
/// a replay folds a whole game.
pub const REPLAY_REQUESTS_PER_MINUTE: usize = 60;
/// SPEC §9.8, R3500000: how many replay folds run at once, 1v1 and co-op together. An opening not in
/// memory folds its whole game off the runtime (R768), about 200 ms of a core on a server of a quarter of
/// one; one keeps the blocking pool free for the live matches' folds.
pub const REPLAY_FOLDS_RUNNING_MAX: usize = 1;
/// SPEC §9.8, R3500000: how long, in ms, an opening not in memory waits for the same match's running fold
/// and for its turn among `REPLAY_FOLDS_RUNNING_MAX` before a 429. Under `API_REQUEST_TIMEOUT_SECONDS`.
pub const REPLAY_FOLD_WAIT_MS: u64 = 5_000;
/// SPEC §9.8, R3500000: the wait a refusal past `REPLAY_FOLD_WAIT_MS` states (`retryAfterMs`, R192): about
/// a long game's fold.
pub const REPLAY_FOLD_RETRY_AFTER_MS: i64 = 2_000;

// ---- Constant-time failure (§9.4, BUILD M6-T1) ----

// §9.4: "Missing, expired and exhausted codes return an identical error in identical time." Every
// redemption response is padded to at least this long, so its time never leaks which check failed; BUILD
// M6-T1 wants the three failures within 5 ms over 50 samples. R107: 250 ms is above a slow Postgres trip.
pub const REDEMPTION_RESPONSE_FLOOR_MS: i64 = 250;

// §9.4: the one client-facing message for missing, expired and exhausted codes: never different in
// text or timing.
pub const REDEMPTION_IDENTICAL_ERROR: &str = "This invite code is invalid.";

// ---- The operator's redemption pause (§9.4) ----

// R4131000 (replacing R106's breaker): no count of failures pauses redemption for everyone. §9.4 steps 2
// and 3 block one profile and one address for their hour; the database's switch (`moderate redemption
// off`) is the only pause.
/// R4131000: seconds this process keeps refusing redemption before the store after the database said it
/// is paused, so presses spend no try.
pub const REDEMPTION_PAUSE_MIRROR_SECONDS: i64 = 600;

// ---- The invite-cluster watch (§9.8) ----

// §9.8 (abuse surface): "watch for clusters of accounts sharing an IP hash." `jackioh-server
// invite-clusters` is that watch: an offline report, never a ban (many people share an address). SPEC
// fixes no threshold or window: advisory defaults.

/// §9.8: how far back the watch counts attempts by default, in seconds. A week: farming takes accounts made
/// over days, which the rate limit's hour never sees. At most `CODE_ATTEMPT_RETENTION_DAYS`.
pub const INVITE_CLUSTER_WINDOW_SECONDS: i64 = 7 * 24 * 3600;
/// §9.8: how many distinct accounts one IP hash must be behind for the watch to list it; a household or
/// dorm stays under.
pub const INVITE_CLUSTER_MIN_ACCOUNTS: i64 = 6;
/// §9.8: how many characters of an IP hash the report prints: enough to tell two apart, too few to stand
/// in for it.
pub const INVITE_CLUSTER_HASH_PREFIX_LEN: usize = 8;

// ---- Matchmaking (§9.5, BUILD M7-T3) ----

/// §9.5: the rating window's starting half-width, in rating points, when a ticket enqueues.
pub const RATING_WINDOW_START: i64 = 100;
/// §9.5: the rating window widens by this many rating points every `RATING_WINDOW_WIDEN_EVERY_SECONDS`.
pub const RATING_WINDOW_WIDEN_BY: i64 = 50;
/// §9.5: the cadence, in seconds, of the rating window's widening.
pub const RATING_WINDOW_WIDEN_EVERY_SECONDS: i64 = 10;
/// R640001: the seconds a ticket waits before its window reaches `MAX_FAIR_GAP`, at a widening. PUBLIC: e2e
/// spec 19 reads it.
pub const RATING_WINDOW_FULL_AFTER_SECONDS: i64 =
    (MAX_FAIR_GAP - RATING_WINDOW_START) / RATING_WINDOW_WIDEN_BY * RATING_WINDOW_WIDEN_EVERY_SECONDS;

// §9.5: "Pairing runs on enqueue plus a sweeper every few seconds"; R108 fixes 3 s, so a ticket is rarely
// left past its next widening.
pub const MATCHMAKER_SWEEP_INTERVAL_SECONDS: i64 = 3;
/// R9573000: how long, in ms, a queue join waits for its pairing sweep before it answers `open` and leaves the
/// sweep to go on. One matchmaker beat. A client polls only once its join is answered, so this and one
/// `SERIES_POLL_SECONDS` poll stay well under `QUEUE_TICKET_STALE_MS`, or the join's own wait would end its
/// ticket. Server-only.
pub const QUEUE_JOIN_WAIT_MS: i64 = 3_000;

/// R9575000: how long whoever asks for a 1v1 match that is still starting waits for it, in seconds, before it is
/// refused as a missing match, which the client retries while the account names the match. A start is a few
/// database round trips, so this is met only by a server in trouble; it stays well under the disconnect grace.
pub const MATCH_START_WAIT_SECONDS: i64 = 20;
/// R9575000: how often such a wait checks that its socket is still there.
pub const MATCH_START_RECHECK_MS: i64 = 1_000;

/// R897000: how long, in ms, a queued ticket may go unheard from before the pairing sweep cancels it. Six
/// missed `SERIES_POLL_SECONDS` polls keep a flaky connection's player, and under `BOT_FALLBACK_MIN_SECONDS`
/// expiry runs before the empty-queue fallback could seat an absent player.
pub const QUEUE_TICKET_STALE_MS: i64 = 12_000;
/// R897000: how many `GET /api/auth/me` reads in a row must say the ticket is gone before the client stops
/// waiting: two, so one slow read cannot end a live queue.
pub const QUEUE_ENDED_AFTER_READS: usize = 2;
/// R4446000: seconds a cancelled queue ticket is kept, from its enqueue, before the hourly purge may delete
/// it: the enqueue's read-back and the pairing's re-read finish within one request. R8776000: also how long a
/// closed arena ticket is kept, from its close, and how long a closed ticket keeps its address hash (a queue
/// ticket's from its enqueue).
pub const QUEUE_TICKET_CANCELLED_KEEP_SECONDS: i64 = 3600;

/// R640002: the window the queue readout counts over, in seconds: the waits of the tickets claimed in it and
/// the games that ended in it.
pub const QUEUE_READOUT_WINDOW_SECONDS: i64 = 3600;
/// R640002: the quantile of a mode's counted waits the expected wait is: the upper quartile, so "usually
/// under" holds three times in four.
pub const QUEUE_WAIT_QUANTILE: f64 = 0.75;
/// R640002: the fewest counted waits a mode needs before the readout states an expected wait.
pub const QUEUE_WAIT_MIN_SAMPLES: usize = 5;
/// R640002: the expected wait is rounded up to the next multiple of this many seconds.
pub const QUEUE_WAIT_STEP_SECONDS: i64 = 10;
/// R1996000: how long, in seconds, the server keeps the queue readout it counted, so every waiting client's
/// polls share one count.
pub const QUEUE_READOUT_CACHE_TTL_SECONDS: i64 = 5;
/// R9581000: how long, in seconds, the server answers `GET /api/leaderboard` from one read of a ladder,
/// counted from when that read began, so every visitor shares it.
pub const LEADERBOARD_CACHE_TTL_SECONDS: i64 = 15;
/// R3207000: how often, in seconds, the lobby's wait rereads the queue readout, beyond
/// `QUEUE_READOUT_CACHE_TTL_SECONDS`. Its `GET /api/auth/me` read keeps `SERIES_POLL_SECONDS`: that keeps
/// the ticket alive (R897000).
pub const QUEUE_POPULATION_POLL_SECONDS: i64 = 30;

/// §9.5: the half-width of the acceptable rating gap for a ticket that has waited `waited_seconds`: starts
/// at `RATING_WINDOW_START`, widens by `RATING_WINDOW_WIDEN_BY` every `RATING_WINDOW_WIDEN_EVERY_SECONDS` to
/// `MAX_FAIR_GAP` (R640001).
pub fn rating_window(waited_seconds: f64) -> f64 {
    let clamped_wait = waited_seconds.max(0.0);
    let widen_steps = (clamped_wait / RATING_WINDOW_WIDEN_EVERY_SECONDS as f64).floor();
    (RATING_WINDOW_START as f64 + widen_steps * RATING_WINDOW_WIDEN_BY as f64).min(MAX_FAIR_GAP as f64)
}

// ---- The hidden rating: Glicko-2 (SPEC §9.12, R603), `jackioh-shared`'s ----

/// The hidden rating's numbers, `jackioh-shared`'s.
pub use jackioh_shared::config::{
    GLICKO_CONVERGENCE, GLICKO_MAX_ITERATIONS, GLICKO_SCALE, GLICKO_TAU, RATING_DEVIATION_START,
    RATING_START, RATING_VOLATILITY_START,
};

// ---- The visible ladder (SPEC §9.12, R605–R608), `jackioh-shared`'s ----
// PUBLIC: the client reads the shape (divisions, pips, placements) to draw a rank it is handed.

/// The visible ladder's numbers, `jackioh-shared`'s.
pub use jackioh_shared::config::{
    JLORIOUS_SIZE, RANK_CONVERGENCE_GAP_PIPS, RANK_CONVERGENCE_PIPS, RANK_DIVISIONS_PER_TIER, RANK_LOSS_PIPS,
    RANK_PIPS_PER_DIVISION, RANK_PLACEMENT_GAMES, RANK_STREAK_BONUS_PIPS, RANK_STREAK_LENGTH,
    RANK_TIER_PERCENTS, RANK_WIN_PIPS, RankTierPercents,
};

/// R2101000: the ranked win streak (R606's `streak`) from which the profile and a ranked match's line show
/// a flame; only the client reads it. Three, where R606's bonus starts, but apart from `RANK_STREAK_LENGTH`.
pub const RANK_STREAK_FLAME_LENGTH: i32 = 3;

// ---- Usernames (SPEC §9.4, R1432–R1435); the checks are `src/username/` ----

/// R1432: the fewest user-perceived characters (extended grapheme clusters) a base name may have: two, so
/// two-character CJK names fit. The `#n` tag never counts.
pub const USERNAME_MIN_LENGTH: usize = 2;
/// R1432: the most user-perceived characters a base name may have.
pub const USERNAME_MAX_LENGTH: usize = 16;
/// R1432: the most combining marks in a row after a letter: enough for scripts that write vowels as marks
/// (Devanagari, Thai), too few for stacked "Zalgo" text.
pub const USERNAME_MAX_MARKS: usize = 3;
/// R1432: raw input longer than this many code points is refused unnormalized, so a huge query costs
/// nothing. Far above `USERNAME_MAX_LENGTH`: one user-perceived character can hold many code points.
pub const USERNAME_INPUT_MAX_CHARS: usize = 256;
/// R1435: how long after a username change the next is allowed (24 hours).
pub const USERNAME_CHANGE_COOLDOWN_SECONDS: i64 = 86_400;
/// R1435: how long the client waits after the last keystroke before asking for a preview.
pub const USERNAME_PREVIEW_DEBOUNCE_MS: i64 = 400;
/// R1434: the base name of every new account's default, `Player#n`.
pub const USERNAME_DEFAULT_BASE: &str = "Player";

// ---- Username sign-in (SPEC §9.4, R1443); route `username_sign_in` in `src/api/auth.rs` ----

/// R1443: in a window, how many refused username sign-ins one address may make, and, counted apart, how
/// many sign-ins, right or wrong, one username may be tried with.
pub const USERNAME_SIGN_IN_ATTEMPTS_PER_WINDOW: usize = 10;
/// R1443: the window `USERNAME_SIGN_IN_ATTEMPTS_PER_WINDOW` counts in (5 minutes).
pub const USERNAME_SIGN_IN_WINDOW_SECONDS: i64 = 300;

// ---- Seasons (SPEC §9.12, R609); the reset is `jackioh-shared`'s ----

/// The season reset's numbers, `jackioh-shared`'s.
pub use jackioh_shared::config::{SEASON_RESET_DEVIATION_BOOST, SEASON_RESET_STRENGTH};
// ---- Action flooding (§9.8) ----

// §9.8: "Per-match rate limit in the actor, per-account rate limit at the API"; SPEC fixes neither number.
// R109: 5 actions a second sustained per match covers legitimate play and blocks a scripted flood.
pub const MATCH_ACTIONS_PER_SECOND: usize = 5;
// R109: 300 requests a minute per account is generous for polling and UI use, and bounds a runaway client.
pub const API_REQUESTS_PER_MINUTE: usize = 300;
/// R835000: how many refused actions from one seat, inside `REJECTION_ALERT_WINDOW_MS`, raise
/// `match.rejections.unusual` (§9.8). Twenty: a lost player mashing End turn stays under it, a flooder
/// crosses it in seconds. Counted strictly over.
pub const REJECTION_ALERT_THRESHOLD: usize = 20;
/// R835000, R835002: the rolling window, in ms, of the rejection and malformed-frame counts. A minute: abuse
/// in a live match (§9.8) is bursty.
pub const REJECTION_ALERT_WINDOW_MS: i64 = 60_000;
/// R1717000: how many requests the API's rate limit (`API_REQUESTS_PER_MINUTE`) refuses one account or
/// address, inside `API_REJECTION_ALERT_WINDOW_MS`, before `api.rejections.unusual` (§9.8). Twenty, as a
/// seat's: a client that waits out `retryAfterMs` (R192) is refused about once per wait, a script that
/// ignores it crosses twenty in a second. Counted strictly over.
pub const API_REJECTION_ALERT_THRESHOLD: usize = 20;
/// R1717000: the rolling window, in ms, `API_REJECTION_ALERT_THRESHOLD` counts in, and the least time between
/// two alerts for one key: the API limit's own minute.
pub const API_REJECTION_ALERT_WINDOW_MS: i64 = 60_000;
/// R2478000: how many verified auth users' profile ids the router remembers (`api::http::KnownProfiles`),
/// so an account whose `API_REQUESTS_PER_MINUTE` is spent is refused before the store is read. Far more
/// accounts than a server hears from in a budget's minute, in about two megabytes; past it the oldest is
/// dropped and reads the store once more.
pub const KNOWN_PROFILES_MAX: usize = 10_000;
/// R835002: how many malformed frames from one seat, inside `REJECTION_ALERT_WINDOW_MS`, the actor answers
/// before it closes that seat's socket; a stale client sends a few, never ten.
pub const MALFORMED_FRAMES_PER_WINDOW: usize = 10;
/// R2609000: the least time between two later hellos of one watcher's socket that the actor answers
/// (R1103000); a sooner one is dropped unanswered. R2686000 holds a player's socket to it too, on
/// `/ws/match` and `/ws/duos`, per socket generation; a reattach's first hello is always answered. A page
/// probes only after its socket was quiet past `WS_PING_INTERVAL_SECONDS` (R1441), so its probe never
/// falls inside this, while a flood gets one view a second. R3214000 holds `/ws/social` hellos to it.
pub const WATCH_HELLO_INTERVAL_MS: i64 = 1_000;
/// R9577000: signed-in sockets one client address may hold at once, `/ws/social`'s counted apart from the
/// others (R3214000). A school, a dorm or a mobile carrier puts hundreds of players behind one address, so an
/// account's own limit does the everyday work and this one only stops a farm: filling it takes fifty accounts.
pub const WS_MAX_CONNECTIONS_PER_ADDRESS: usize = 500;
/// R9577000: sockets one client address may hold whose token is not checked yet, a refused one counted until
/// it is gone; the next upgrade is 429 before the handshake is read. A few score, so a class that reconnects
/// at once after a restart gets through in a retry or two, while a flood without accounts stops here.
pub const WS_MAX_HANDSHAKES_PER_ADDRESS: usize = 64;
/// R9577000: signed-in sockets one account may hold at once, whatever its addresses. What a whole address
/// had before, so no player holds fewer: one a game, one while it reconnects, and room for other tabs.
pub const WS_MAX_CONNECTIONS_PER_ACCOUNT: usize = 10;
/// R9577000: what a socket's read buffer starts at, allocated and written whole as it opens; it grows to the
/// message it reads, `MAX_FRAME_BYTES` at most. The library's own 128 KiB would be most of a quiet socket.
pub const WS_READ_BUFFER_BYTES: usize = 4 * 1024;
/// R1441: how often the server pings an attached match socket: well under the 60-second idle limit common
/// proxies hold. Only attached sockets are pinged, so an idle server still sleeps.
pub const WS_PING_INTERVAL_SECONDS: i64 = 15;
/// R1441: how long a match socket may send no frame (a pong counts) before the server drops it, which is a
/// disconnect and starts the seat's grace (§9.5, R79). Three ping intervals, so a slow mobile link stays.
pub const WS_IDLE_TIMEOUT_SECONDS: i64 = 45;
/// How long a socket the server closed waits for the peer's half of the closing handshake before
/// the connection is dropped.
pub const WS_CLOSE_HANDSHAKE_TIMEOUT_SECONDS: i64 = 30;
/// R1441, §9.8: how many frames a match socket's outgoing queue holds before the socket is closed for not
/// reading; views are full snapshots, so a reconnect loses nothing.
pub const WS_OUTBOX_MAX_FRAMES: usize = 256;

// ---- The reaper (§9.5) ----

// §9.5: "a reaper resolves anything past the ceiling"; R108 fixes its cadence at 30 s: a stuck match is
// resolved promptly without scanning `matches` too often.
pub const MATCH_REAPER_INTERVAL_SECONDS: i64 = 30;
/// R1450: how long past its `ceiling_at` an `open` matches row stays before the reaper deletes it
/// (`api::results::reap_open_matches`): outlasts a start after a room's expiry or a queue claim and a
/// Conquest series' first game (`SERIES_PICK_SECONDS + SERIES_START_GIVE_UP_SECONDS`).
pub const OPEN_MATCH_REAP_GRACE_SECONDS: i64 = 5 * 60;
/// §9.5's "every ending records a result", under two first writers at once (a live actor and the reaper
/// on one match). Neither read sees the other's uncommitted write, so the loser learns only when its
/// insert hits `results_pkey` and reruns the write, which returns the winner's row or, if the winner
/// rolled back, lands this one. Three losses in a row is a storm (R263).
pub const RESULT_WRITE_ATTEMPTS: usize = 3;
/// R9579000: how long a ranked result waits for any one lock another transaction holds before it fails and
/// gives its connection back (`Tx::ranked_share_seasons`). Under the pool's 10 s checkout wait, so a request
/// queued behind it gets the connection first; the match actor's tries (R1437) write the result later.
pub const RANKED_LOCK_TIMEOUT_MS: i64 = 5_000;
/// R1437: how many times the match actor tries to write a finished game's result
/// (`api::results::record_result`) before it lets go of the match. A failed try leaves the match `live`;
/// three outlast a store blip, the R1437 rebuild an outage.
pub const MATCH_RECORD_RESULT_ATTEMPTS: usize = 3;
/// R1437: the wait before the actor's second try at a result, doubled before each later one.
pub const MATCH_RECORD_RESULT_BACKOFF_MS: i64 = 250;
/// The fewest logged actions a match must hold for the restart drain to checkpoint it
/// (`actor::checkpoint`): a shorter log is cheap to fold whole. A co-op or 2v2 match's too, whose actor
/// also stores one at every seq that is a multiple of it, so a crash costs at most this many rows' fold.
/// A daily game reads none: it stores one after every action it logs (R8433001).
pub const MATCH_CHECKPOINT_MIN_ACTIONS: i64 = 32;
/// The shape of a checkpoint's body and of what the server folds a log to; a checkpoint stamped with
/// another is refused and the whole log folded. Bump it when a server change alters the body
/// (`actor::checkpoint::CheckpointBody`, `duos::checkpoint::DuosCheckpointBody`), a rebuild's setup
/// (`Registry::rebuild`, `DuosRegistry::rebuild`) or the bot turns it reads
/// (`telemetry::replay_with_bots`). A change
/// to the engine, the cards, `actor/engine.rs`, `actor/telemetry.rs` or `duos/engine.rs` needs none: the
/// rules fingerprint (`build.rs`) refuses those, unless the whole log's fold refuses a row too (R8433000).
pub const MATCH_CHECKPOINT_VERSION: i32 = 1;

// ---- Bug reports (`bug_reports.rs`) ----

/// The repository a report is filed in when `CREATE_ISSUES_TOKEN` is set and `GITHUB_ISSUES_REPO` is not.
pub const BUG_REPORT_REPO_DEFAULT: &str = "Jlore-Studios/JackiOh";
/// GitHub's REST API.
pub const BUG_REPORT_API_URL: &str = "https://api.github.com";
/// The labels a report carries: a micro patch's type, the night bot's queue (bot/README.md), the strong tier
/// (CLAUDE.md rule 11) and the front of the queue.
pub const BUG_REPORT_LABELS: &[&str] = &["patch", "bot:build", "difficulty:hard", "priority:high"];
/// How many issues one process opens in `BUG_REPORT_WINDOW_MS`, one per failure signature
/// (`bug_reports::Signature`). A determinism break shows on every match a deploy rebuilds, which share
/// a signature; a signature past this is only logged.
pub const BUG_REPORTS_PER_WINDOW: usize = 5;
/// The window `BUG_REPORTS_PER_WINDOW` counts in.
pub const BUG_REPORT_WINDOW_MS: i64 = 60 * 60 * 1000;
/// How long one request to GitHub may take before the report is given up.
pub const BUG_REPORT_TIMEOUT_MS: u64 = 10_000;
/// How many refused actions a report lists one by one; the rest are counted.
pub const BUG_REPORT_LISTED_ACTIONS: usize = 10;
/// How many matches one signature's issue lists. Each edits the issue's body, so this bounds the edits; a
/// later match is only logged (`bug.found`).
pub const BUG_REPORT_LISTED_MATCHES: usize = 20;

// ---- Alerts (`alerts.rs`): a GitHub issue and an email ----

/// An event makes at most one notice in this long per process; the rest are counted and the next notice
/// says how many.
pub const ALERT_WINDOW_MS: i64 = 60 * 60 * 1000;
/// How many alerts wait for the notifier's task before a new one is dropped (its log line stays).
pub const ALERT_QUEUE: usize = 64;
/// The labels an alert's issue carries: the repository's type and `human`, which keeps the bots off it.
pub const ALERT_ISSUE_LABELS: &[&str] = &["architecture", "human"];
/// Events whose own issue is filed elsewhere (`bug.found`, `bug_reports.rs`). They are still emailed.
pub const ALERTS_FILED_ELSEWHERE: &[&str] = &["bug.found"];
/// Resend's API.
pub const ALERT_EMAIL_API_URL: &str = "https://api.resend.com/emails";
/// Who an alert's email is from: an address on the domain Resend sends jackioh.com's mail for.
pub const ALERT_EMAIL_FROM: &str = "JackiOh alerts <no-reply@jackioh.com>";
/// How many alert emails one process sends in `ALERT_EMAIL_DAY_MS`: well under Resend's free 100 a day,
/// which the sign-in mail shares.
pub const ALERT_EMAILS_PER_DAY: usize = 10;
/// The day `ALERT_EMAILS_PER_DAY` counts in.
pub const ALERT_EMAIL_DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// How long the request to Resend may take before the email is given up; GitHub's take
/// `BUG_REPORT_TIMEOUT_MS`.
pub const ALERT_TIMEOUT_MS: u64 = 10_000;

// ---- Client errors: a browser crash, alerted as `client.error` ----

/// The longest error message a client report keeps; the rest is cut. The web reads it too.
pub const CLIENT_ERROR_MESSAGE_MAX_CHARS: usize = 300;
/// The longest stack a client report keeps; the rest is cut. The web reads it too.
pub const CLIENT_ERROR_STACK_MAX_CHARS: usize = 2000;
/// The longest route or catalog version a client report keeps.
pub const CLIENT_ERROR_FIELD_MAX_CHARS: usize = 64;
/// The largest client report body, in bytes of its compact JSON (`parsed_body_bytes`), refused before it is counted.
pub const CLIENT_ERROR_BODY_MAX_BYTES: usize = 8192;
/// How many client reports one address may send in `CLIENT_ERROR_WINDOW_MS`.
pub const CLIENT_ERROR_REPORTS_PER_ADDRESS: usize = 10;
/// How many client reports one account may send in `CLIENT_ERROR_WINDOW_MS`, from any address.
pub const CLIENT_ERROR_REPORTS_PER_ACCOUNT: usize = 10;
/// The window of both client-report limits.
pub const CLIENT_ERROR_WINDOW_MS: i64 = 10 * 60 * 1000;
/// What raised a client report: a route-boundary error, an uncaught `error` event or an `unhandledrejection`.
pub const CLIENT_ERROR_TRIGGERS: &[&str] = &["boundary", "error", "unhandledrejection"];

// ---- Glitch (SPEC §7, R678, R679) ----

/// R678: how many other players' last server boards a match samples as it is created, one per seat, for a
/// Glitch's boards outcome.
pub const GLITCH_BOARDS_SAMPLED: usize = 2;
/// SPEC §11 R148: the close code of a socket refused for want of a verified token, read as HTTP's 401. The
/// client reads it (`apps/web/src/game/net.ts`) to settle on the refusal rather than reconnect (R1115000).
pub const WS_CLOSE_UNAUTHORIZED: u16 = 4401;
/// SPEC §11 R148: the close code of a socket refused for not being allowed to see its game, read as HTTP's 403.
pub const WS_CLOSE_FORBIDDEN: u16 = 4403;
/// SPEC §11 R148: the close code of a socket refused for naming no such game, read as HTTP's 404.
pub const WS_CLOSE_NOT_FOUND: u16 = 4404;
/// R679: the WebSocket close code a voided match's sockets get, beside `MATCH_VOIDED_CLOSE_REASON`
/// (`actor/protocol.rs`): 4000–4999 is the application range, read as HTTP's 410 Gone.
pub const MATCH_VOIDED_CLOSE_CODE: u16 = 4410;
/// R3694000: what the reaper closes a finished match's still-open sockets with (seats' and watchers', 1v1
/// and co-op) once `REMATCH_OFFER_TTL_MS` has passed since its end. Final: no client reconnects on it.
pub const MATCH_OVER_CLOSE_CODE: u16 = 4411;
/// R3767000: the close code a seat's replaced socket gets when a newer socket of the same account takes
/// the seat (a second tab or device), 1v1 and co-op, beside `SEAT_TAKEN_CLOSE_REASON`. No client
/// reconnects on it, so two clients of one account stop taking the seat from each other.
pub const SEAT_TAKEN_CLOSE_CODE: u16 = 4412;
/// R3767000: the reason that close carries.
pub const SEAT_TAKEN_CLOSE_REASON: &str = "this game is open somewhere else";
/// R9577001: the close code of a socket past `WS_MAX_CONNECTIONS_PER_ACCOUNT`. The client says so and retries.
pub const WS_CLOSE_ACCOUNT_FULL: u16 = 4413;
/// R9577001: the reason that close carries.
pub const WS_CLOSE_ACCOUNT_FULL_REASON: &str = "too many tabs or devices are connected to your account";
/// R9577001: the close code of a socket past `WS_MAX_CONNECTIONS_PER_ADDRESS`. The client says so and retries.
pub const WS_CLOSE_ADDRESS_FULL: u16 = 4414;
/// R9577001: the reason that close carries.
pub const WS_CLOSE_ADDRESS_FULL_REASON: &str = "too many players are connected from your network";

// ---- Saved decks and trios (SPEC §9.4, R250–R256); PUBLIC ----

/// R250: how many named decks a profile may save. Mirrored in `app.settings` (0007).
pub const MAX_SAVED_DECKS: usize = 10;
/// R252: how many trios a profile may save. Mirrored in `app.settings` (0007).
pub const MAX_SAVED_TRIOS: usize = 5;
/// R250, R252: the longest deck or trio name, in characters once trimmed: short enough for a tab or list
/// row. Mirrored in `app.settings` (0007).
pub const DECK_NAME_MAX_LENGTH: usize = 40;
/// §9.4, R3212001: the most items, saves and deletions together, one `POST /api/decks/sync` carries: every
/// deck and trio a profile can hold, so one autosave pass fits. A longer list is 400, running none.
pub const DECK_SYNC_ITEMS_MAX: usize = 2 * (MAX_SAVED_DECKS + MAX_SAVED_TRIOS);
/// R250: the most draft issues one refused save lists in its `details`: a real deck breaks D1–D4 about
/// fifty times; junk ids could bloat the answer.
pub const DRAFT_ISSUES_REPORTED_MAX: usize = 50;
/// R255: the deck-code format's version. Version 2 (docs/classic-sets.md B2.2) writes each card's set with
/// its number (`catalog_number_set_offset`); any other version but `DECK_CODE_CORE_ONLY_VERSION` is
/// refused. A later set leaves the version alone (R1410).
pub const DECK_CODE_VERSION: i32 = 2;
/// R255: the one older deck-code version still read: codes numbered in Core.
pub const DECK_CODE_CORE_ONLY_VERSION: i32 = 1;

/// R255, R339 (B2.2), R1410: a card's catalog number in a version 2 deck or trio code is its §5 index plus
/// its set's offset, a stride per place in the catalog order, as LEB128. No set holds 1000 cards.
pub const CATALOG_NUMBER_SET_STRIDE: i32 = 1000;

/// R255, R339, R1410, R3114000: a set's offset in a version 2 deck or trio code: its place in the catalog
/// order (`CATALOG_SETS`) times `CATALOG_NUMBER_SET_STRIDE`, or `None` for a set the catalog does not order
/// (Boss, Boss-X). A set's row is appended and never moved, so an older code reads as it did (R1420,
/// R1178000, R1857000). The client reads the shipped offsets (`CATALOG_NUMBER_SET_OFFSETS`,
/// `serverConfig.ts`).
pub fn catalog_number_set_offset(set: SetName) -> Option<i32> {
    let place = CATALOG_SETS.iter().position(|listed| *listed == set)?;
    i32::try_from(place)
        .ok()
        .map(|place| place * CATALOG_NUMBER_SET_STRIDE)
}
/// R255: raw deck-code input longer than this is refused unread. A v1 code for a full deck with the longest
/// name is under 200 characters; the rest is room for a chat client's wrapping.
pub const DECK_CODE_MAX_INPUT_LENGTH: usize = 512;
/// R256: how long the builder waits after the last edit before it saves.
pub const DECK_AUTOSAVE_DEBOUNCE_MS: i64 = 800;
/// R256: how long the builder waits before it tries a failed save again.
pub const DECK_AUTOSAVE_RETRY_SECONDS: i64 = 5;
/// R2100000: how many earlier versions the account keeps of one deck; a save past it drops the oldest.
pub const DECK_VERSIONS_KEPT: usize = 20;
/// R2100000: a save this soon after the deck's newest version replaces it, so a burst of edits is one
/// version. The window runs from the newest version's own save.
pub const DECK_VERSION_DEBOUNCE_MS: i64 = 60_000;
/// R339: the trio-code format's version. Version 2 writes each deck as a version 2 deck code does; any
/// other version but `TRIO_CODE_CORE_ONLY_VERSION` is refused.
pub const TRIO_CODE_VERSION: i32 = 2;
/// R339: the one older trio-code version still read: decks with Core numbers.
pub const TRIO_CODE_CORE_ONLY_VERSION: i32 = 1;
/// R339: raw trio-code input longer than this is refused unread. A trio code is about 200 characters for
/// ASCII names and under 1,100 at worst; the rest is room for a chat client's wrapping.
pub const TRIO_CODE_MAX_INPUT_LENGTH: usize = 2048;

// ---- Queue modes and the Conquest series (SPEC §9.5, R257–R264, R330–R338) ----

/// R330, R333, R334: the series' wins needed, its most games and its pick clock, `jackioh-shared`'s.
pub use jackioh_shared::config::{SERIES_MAX_GAMES, SERIES_PICK_SECONDS, SERIES_WINS_NEEDED};
/// R263: how often the series sweeper runs (pick clocks, and games a restart left unstarted).
pub const SERIES_SWEEP_INTERVAL_SECONDS: i64 = 5;
/// R263: how long a series game may sit unstarted before the sweeper starts it: longer than any request
/// starting it itself, so the sweeper never races a live start.
pub const SERIES_START_GRACE_SECONDS: i64 = 15;
/// R263: how long a series game may sit with its picks in and no match before the series is given up as
/// abandoned (unrated): a game unstarted this long cannot start, and both players would be held out of the
/// queue. Eight sweeps past the grace.
pub const SERIES_START_GIVE_UP_SECONDS: i64 = 120;
/// R263: how many times one request re-reads a series and re-applies its transition after losing the
/// compare-and-set, before a 409. Each loss is another writer's transition, so three in a row is a storm.
pub const SERIES_WRITE_ATTEMPTS: usize = 3;
/// How often the series screen and the match screen's series banner re-read the series; the banner (and the
/// rematch buttons, R3207002) only while no open match socket pushes it (R3213000).
pub const SERIES_POLL_SECONDS: i64 = 2;
/// R3213000: the version of the match socket's post-game frames (`jackioh_shared::host::post_game`); a
/// client polls when it does not know the one sent, so a changed shape takes the next number.
pub const POST_GAME_FRAME_VERSION: u32 = 1;
/// R3207001: how often, in seconds, the live-game banner (landing and practice pages) rereads the account
/// for the game it names. The queue follow keeps `SERIES_POLL_SECONDS` for the ticket's sake (R897000).
pub const LIVE_GAME_POLL_SECONDS: i64 = 10;
/// How long the lobby shows "Match found! Taking you to your game…" before navigating, so the pairing
/// reads as an arrival: a `setStatus` then a synchronous `navigate` never paints.
pub const MATCH_FOUND_NAV_DELAY_MS: i64 = 1200;

// ---- Tutorial progress on the account (SPEC §9.10, R320) ----
// The lessons are the client's; the server stores ids it does not interpret, so these only bound them.

/// R320: the most completed-lesson ids one account keeps. The path has five lessons (R2205003): room to
/// grow, and a bound on junk ids. Mirrored in `app.settings` (0011).
pub const TUTORIAL_LESSONS_MAX: usize = 32;
/// R320: the longest lesson id the server accepts, in characters; a lower-case slug (`basics`). Mirrored
/// in `app.settings` (0011).
pub const TUTORIAL_LESSON_ID_MAX_LENGTH: usize = 40;

// ---- Player settings on the account (SPEC §9.1, R633, R634) ----
// The settings are the client's; the server stores flat values it does not interpret, so these only bound
// them.

/// R633: the most setting groups one account keeps (the client has five, R1295000). Mirrored in
/// `app.settings` (0018).
pub const PLAYER_SETTINGS_GROUPS_MAX: usize = 8;
/// R633: the most settings in one group.
pub const PLAYER_SETTINGS_KEYS_MAX: usize = 32;
/// R633: the longest group id or setting name, in characters (camelCase or kebab-case words).
pub const PLAYER_SETTINGS_NAME_MAX_LENGTH: usize = 40;
/// R633: the most text one account's stored groups may come to, in bytes: it bounds a body of junk.
/// Mirrored in `app.settings` (0018).
pub const PLAYER_SETTINGS_BYTES_MAX: usize = 4096;

// ---- Public card and player statistics (SPEC §9.11, R654) ----

/// R654, amended by R1367000: the live games a card's stats window logs before its public figures are
/// live-only. The engine's, as is the window (`jackioh_engine::wire::stats::window`).
pub use jackioh_engine::config::PUBLIC_STATS_MIN_LIVE_GAMES;

/// §9.11 (R377): the fewest in-deck games a card needs before `jackioh-server balance-watch` may flag it.
/// Above `CARD_STATS_MIN_SAMPLE` (20): under 20 is listed as not enough games, 20–39 shows its figures as
/// watched. The flag reads a z-score, as 55% is noise at 20 games.
pub const BALANCE_WATCH_MIN_GAMES: i64 = 40;
/// §9.11 (R377): the |z-score| against 50% at and above which `balance-watch` flags a card with at least
/// `BALANCE_WATCH_MIN_GAMES` in-deck games. Advisory.
pub const BALANCE_WATCH_Z_THRESHOLD: f64 = 2.5;
/// §9.11 (R377): the |played delta| (played win rate minus drawn-but-not-played) at and above which
/// `balance-watch` flags a card with `BALANCE_WATCH_MIN_GAMES` in-deck games, whatever its win rate: a big
/// gap marks a card the AI pilot cannot use.
pub const BALANCE_WATCH_PLAYED_DELTA_THRESHOLD: f64 = 0.15;

/// R654: the card statistics filters' top cost bucket, "6+" (6 or more), as the deckbuilder's CURVE_TOP.
pub const CARD_STATS_CURVE_TOP: i32 = 6;

/// Cache-Control max-age, in seconds, of the public card statistics endpoints. R5274000: five minutes, so a
/// deploy's patch shows within them.
pub const CARD_STATS_MAX_AGE_SECONDS: i64 = 300;

/// How long the server keeps the card statistics' snapshot and every figure cut from it, from when its
/// load finished (R978000, R3067000, R5245000). R5274000: six hours, as each reload read about 120 MiB;
/// a read past this answers at once with what is held. A dev account's Fetch live
/// (`POST /api/dev/stats-refresh`) lets them go.
pub const CARD_STATS_CACHE_TTL_SECONDS: i64 = 21_600;

/// R4677000: after every patch of the newest patch's line (its `major.minor`), how many of the line before's
/// newest patches anyone but a dev account may read on `/stats`.
pub const PUBLIC_STATS_PATCHES_LINE_BEFORE: usize = 2;

/// R4677000: how many of the newest patches anyone but a dev account may always read on `/stats`, when more
/// than the newest line's patches and `PUBLIC_STATS_PATCHES_LINE_BEFORE` more.
pub const PUBLIC_STATS_PATCHES_NEWEST: usize = 5;

/// R5245000: how long past its time a kept card statistic no read renewed stays served while its next one
/// is worked out (`api::stats::kept_cell`).
pub const CARD_STATS_KEPT_IDLE_SECONDS: i64 = 3600;

/// R978000, R2491000: how many computed reports each of the card statistics' kept stores
/// (`api::stats::KeptReports`) holds, each for `CARD_STATS_CACHE_TTL_SECONDS`; another drops the oldest.
/// The card drill-down keeps at most 24.
pub const CARD_STATS_KEPT_REPORTS: usize = 256;

/// R7748000: how many on-demand card-totals loads and cuts run at once (`api::stats::LoadPermits`).
pub const CARD_STATS_LOADS_AT_ONCE: usize = 1;

/// R8053000: what `tests/stats_memory_sequence.rs` lets the card statistics hold and peak at, so a server
/// booted at about 155 MiB stays under #6006's 512 MiB. Measured when set: 715 MiB held and a 782 MiB peak
/// before, 93 and 196 after. R8340002 gave `tests/stats_memory_versions.rs` its own.
pub const CARD_STATS_MEMORY_BUDGET_BYTES: usize = 256 * 1024 * 1024;

/// SPEC §11 R8340002: `tests/stats_memory_versions.rs`' peak and hold above the store. Measured when set:
/// a 191 MiB peak before, 141 after. It had grown to 168 two days on; R8714000 took it to 113.
pub const PLAY_VERSIONS_MEMORY_BUDGET_BYTES: usize = 168 * 1024 * 1024;

/// SPEC §11 R8340003: `tests/stats_memory_files.rs`' peak above the app. Measured when set: a 266 MiB peak
/// before, 134 after.
pub const STATS_FILES_MEMORY_BUDGET_BYTES: usize = 160 * 1024 * 1024;

/// SPEC §11 R8053000: the kept windows' weight, as JSON bytes; they held about 1.5 times this when set. 24 MiB until
/// #9689, when the catalog's growth alone took the peak past `CARD_STATS_MEMORY_BUDGET_BYTES`.
pub const CARD_STATS_KEPT_WINDOWS_BYTES: usize = 16 * 1024 * 1024;

/// R654: how many co-played cards a card's drill-down (`GET /api/stats/cards/:id`) lists, most games first.
pub const CARD_STATS_CO_PLAYED_TOP: usize = 10;

// R5387000: a card's totals keep `CO_PLAYED_KEPT` co-played cards, so the list never asks for more.
const _: () = assert!(CARD_STATS_CO_PLAYED_TOP <= jackioh_engine::config::CO_PLAYED_KEPT);

/// R5366000: the swing buckets a `card_tallies` sums column holds a slot pair for on each side of the first
/// turn, `-N..=-1` and `1..=N` (R4552001's `swing_bucket`). Migration 0106's back-fill writes 10, so a
/// change of the engine's bound is a migration too.
pub const CARD_TALLIES_SWING_BUCKETS: i32 = 10;

// R5366000: the layout holds every bucket the engine counts, and no other.
const _: () = assert!(CARD_TALLIES_SWING_BUCKETS == jackioh_engine::config::SWING_TURN_BUCKETS);

/// R5366000: a `card_tallies` sums column's length (`card_tallies_<col>_check`): `[turns, Σq]` for each
/// bucket from `-N` to `N` but 0, then the three `moments` and the `cluster` (R4552001's `SwingSums`).
pub const CARD_TALLIES_SWING_SLOTS: usize = 4 * CARD_TALLIES_SWING_BUCKETS as usize + 4;

/// R5368000: how many versions one pass of the retention loop rolls up (`api::stats::roll_up_totals`),
/// oldest first, each in its own transaction; the cap bounds a pass's time and egress.
pub const STATS_ROLL_UP_VERSIONS_PER_PASS: usize = 20;

/// R4681001: how many entries each of the Hall of Fame's four lists (`GET /api/stats/hall-of-fame`) holds.
pub const HALL_OF_FAME_LIST_LEN: usize = 10;

/// R1583000: how long, in seconds, the server keeps the play rates (`GET /api/stats/play-rates`), and the
/// `Cache-Control` max-age it answers with.
pub const PLAY_RATES_REFRESH_SECONDS: i64 = 3600;

/// R1583000: the human live seats that must have held a card before its play rate is listed.
pub const PLAY_RATES_MIN_GAMES: i64 = 20;

/// R1044000: how many game records one transaction folds into the totals, in `stats-import` and
/// the retention loop. A batch rewrites each card row it touches once.
pub const STATS_FOLD_BATCH_RECORDS: usize = 500;

/// SPEC §11 R8150000: the format of the development lanes' statistics files (`db::stats_files`); a reader
/// refuses a directory written in another.
pub const STATS_FILES_FORMAT: u32 = 1;

/// R8150000: the most JSON one part of the statistics files holds before gzip. Gzip shrinks the totals some
/// nine times, so a part stays far below Cloudflare's 25 MiB static asset cap
/// (`apps/web/scripts/check-assets.mjs`) even at a third of that.
pub const STATS_FILE_PART_BYTES: usize = 48 * 1024 * 1024;

/// Cache-Control max-age, in seconds, of the public player statistics endpoints.
pub const PLAYER_STATS_CACHE_TTL_SECONDS: i64 = 60;

/// The most players a page of GET /api/stats/players returns.
pub const PLAYER_STATS_PAGE_LIMIT: usize = 50;

/// R8067000: the highest numbered page `GET /api/stats/players` answers without a `before` cursor.
/// Twenty pages (1,000 rows) keep numbered browsing and bookmarks working while the worst accepted
/// offset falls from ~2.1B rows to 950; anything deeper walks the `nextBefore` cursor instead.
pub const PLAYER_STATS_PAGE_BOUND: u64 = 20;

pub const PLAYER_STATS_PAGE_MAX: u64 = (i32::MAX as u64) / (PLAYER_STATS_PAGE_LIMIT as u64) + 1;

const _: () = assert!(PLAYER_STATS_PAGE_BOUND < PLAYER_STATS_PAGE_MAX);

/// R6388000: how far a players cursor's `updatedAt` may lead the clock (as `REPLAY_CURSOR_FUTURE_MAX_MS`).
pub const PLAYER_STATS_CURSOR_FUTURE_MAX_MS: i64 = MS_PER_DAY;

/// The most characters (counted as characters, not bytes) the *keyed* `GET /api/stats/players`
/// `?search=` term may hold before it is refused with 400. The store matches `username_key(term)`
/// by substring against `username_key || '#tag'`, so the guard keys the term first and refuses only
/// what is longer than any searchable stored string. A stored base holds at most
/// `USERNAME_MAX_LENGTH` (16) graphemes of up to four scalar characters (a letter, digit or `_` plus
/// up to `USERNAME_MAX_MARKS` trailing marks: marks are refused unless they follow a letter, and a
/// fourth in a row is refused; NFKC runs before the checks, so conjoining sequences are already
/// composed), the case fold widens a few scalars (`ß` folds to `ss`), and the tag adds `#` plus at
/// most ten digits (`int`), keeping every searchable stored string well under 256 characters.
/// If the username shape ever grows past this, revisit the cap.
pub const PLAYER_SEARCH_MAX_CHARS: usize = 256;

/// §9.11, R1436: the fewest keyed characters a `GET /api/stats/players?search=` term may hold before it is
/// refused with 400, the username floor the admin search takes too (§14.10, R6080000), so the two
/// cannot drift apart. A 1-character `LIKE '%term%'` has no trigram to narrow it, and each typed prefix
/// is its own cached URL.
pub const PLAYER_STATS_SEARCH_MIN_CHARS: usize = ADMIN_PLAYERS_NAME_MIN_LENGTH;

/// The most text one account's stored player statistics JSON may come to, in bytes, bounding the request
/// body, measured as `parsed_body_bytes` (R1142000: 771 entries came to 67,445 bytes; R8144000: 1,537,
/// the Vainglorious release's, came past 131,072).
pub const PLAYER_STATS_BYTES_MAX: usize = 262_144;

// ---- Play telemetry (SPEC §9.11, R1442): human pacing, for the ladder bots ----

/// R1442: the fewest human think times a bucket needs before `jackioh-server timing-fit` fits it.
pub const TIMING_FIT_MIN_SAMPLES: usize = 30;

// R639000: the rest of a person's habits a ladder bot copies, each a row `jackioh-server timing-fit`
// prints and a person pastes over the row here. A `samples: 0` row is a hand-set prior, kept until a fit
// with `TIMING_FIT_MIN_SAMPLES` behind it replaces it.

/// R639000: the quantiles of the observed delays an emote delay window runs between.
pub const TIMING_FIT_DELAY_QUANTILES: (f64, f64) = (0.1, 0.9);

/// R639000: the quantile of the turns people conceded on that a concession's `min_turn` is.
pub const TIMING_FIT_CONCEDE_TURN_QUANTILE: f64 = 0.1;

// ---- Ladder bots (SPEC §9.5, §9.12, R1453, R1454, R1451, R1452) ----
// What a bot decides is `crates/shared/src/config.rs`'s; here is the server's own: the calibration's, the
// pool's refresh and the stale start.

/// R748000: games each pair of strengths plays in a calibration; at 40 the offsets' errors were about 28 Elo.
pub const BOT_CALIBRATION_GAMES_PER_PAIR: usize = 100;
/// R748000: the fewest games a pair plays, and the fewest rated games against people the live anchor accepts.
pub const BOT_CALIBRATION_MIN_GAMES: usize = 30;
/// R748000: drawn games added to each pair's tally and the live read, so a sweep fits a finite offset.
pub const BOT_CALIBRATION_PRIOR_GAMES: f64 = 1.0;
/// R748000: steps of the Bradley-Terry fit.
pub const BOT_CALIBRATION_FIT_ITERATIONS: usize = 1000;
/// R748000: halvings of the live anchor's rating search.
pub const BOT_CALIBRATION_BISECTIONS: usize = 100;
/// R748000: how far past the opponents' lowest and highest rating that search looks, in rating points.
pub const BOT_CALIBRATION_SEARCH_SPAN: f64 = 2000.0;
/// R748000: moves a calibration game plays before it is left out as unfinished.
pub const BOT_CALIBRATION_MAX_ACTIONS: usize = 3000;
/// R748000: actions one turn may take before its game is left out as unfinished: a turn this long is a
/// loop; the longest of 100 sampled games took 20.
pub const BOT_CALIBRATION_MAX_TURN_ACTIONS: usize = 30;
/// R1560000: the deviation each AI promotion adds to a ladder bot's rating.
pub use jackioh_shared::config::BOT_PROMOTION_DEVIATION_BOOST;

/// R1454: how often the server sizes the pool again (and once as it boots).
pub const BOT_POOL_REFRESH_INTERVAL_SECONDS: i64 = 3600;

/// R6004000: how often the pool looks for the kept win-rate table while bots it dealt lean on none.
pub const BOT_POOL_WIN_RATES_RETRY_SECONDS: i64 = 300;
/// R1555000: the rated wins a grinder needs while grinding to step up one strength.
pub const BOT_GRIND_STEP_GAMES: i32 = 10;
/// R1555000: the most matches between two bots that are live at once.
pub const BOT_VS_BOT_MAX_LIVE: usize = 1;
/// R1989000: the stream label the seat coin is drawn on. Every 1v1 door seats its two profiles by one draw
/// of the match or series seed on `{seed}:seats` at cursor 0, beside the dealt-deck streams (R258) and the
/// emote stream (R1341), so a fixed seed always seats the same way.
pub const SEAT_COIN_LABEL: &str = "seats";
/// R1454: how old a match a bot was claimed for may be and still be `open` before the queue's sweeper
/// frees the bot and its player and discards it: a start a crash or restart cut off.
pub const BOT_STALE_START_SECONDS: i64 = 60;

// ---- Ladder bots' cosmetics (SPEC §14.2, R1834005, R1834006) ----
// A bot wears a loadout drawn as a person's (R1452) while it owns nothing (R1454). The draw, fits and
// priors are `jackioh-shared`'s; the fits are pasted from `jackioh-server cosmetics-fit`.

/// R1834006: how far back `cosmetics-fit` reads people's frozen loadouts, in days.
pub const BOT_COSMETIC_FIT_WINDOW_DAYS: i64 = 90;

// ---- Millisecond helpers ----

/// R79: `PROMPT_CLOCK_SECONDS` in milliseconds.
pub const PROMPT_CLOCK_MS: i64 = PROMPT_CLOCK_SECONDS * 1000;
/// R268: `MULLIGAN_CLOCK_SECONDS` in milliseconds.
pub const MULLIGAN_CLOCK_MS: i64 = MULLIGAN_CLOCK_SECONDS * 1000;
/// R79: `DISCONNECT_GRACE_SECONDS` in milliseconds.
pub const DISCONNECT_GRACE_MS: i64 = DISCONNECT_GRACE_SECONDS * 1000;
/// R79: `MATCH_CEILING_MINUTES` in milliseconds.
pub const MATCH_CEILING_MS: i64 = MATCH_CEILING_MINUTES * 60 * 1000;
/// R1435: `USERNAME_CHANGE_COOLDOWN_SECONDS` in milliseconds.
pub const USERNAME_CHANGE_COOLDOWN_MS: i64 = USERNAME_CHANGE_COOLDOWN_SECONDS * 1000;
/// R1443: `USERNAME_SIGN_IN_WINDOW_SECONDS` in milliseconds.
pub const USERNAME_SIGN_IN_WINDOW_MS: i64 = USERNAME_SIGN_IN_WINDOW_SECONDS * 1000;
/// R1450: `OPEN_MATCH_REAP_GRACE_SECONDS` in milliseconds.
pub const OPEN_MATCH_REAP_GRACE_MS: i64 = OPEN_MATCH_REAP_GRACE_SECONDS * 1000;

// ---- Social: friends, presence, challenges, chat ----
// SPEC S7. PUBLIC: the client reads the heartbeat, the poll, the chat's caps and a challenge's life.

/// B43: friend requests one account may send in an hour; the next is 429.
pub const FRIEND_REQUESTS_PER_HOUR: usize = 20;
/// R4008001: friend requests one address (R190) may send in an hour across its accounts; the next is 429.
pub const FRIEND_REQUESTS_PER_ADDRESS_PER_HOUR: usize = 60;
/// B43: friends one account may hold; a request or accept past it is 409 `friend_cap`.
pub const MAX_FRIENDS: i64 = 200;
/// B47: a friend is online while their last heartbeat is at most this old.
pub const PRESENCE_TTL_MS: i64 = 90_000;
/// B47, R3210000: how long a signed-in client goes with no signed-in request before it sends
/// `POST /api/presence`: half the TTL, so one lost beat never shows a friend offline.
pub const PRESENCE_HEARTBEAT_MS: i64 = 45_000;
/// R3210000: the least time between two writes of one account's presence row by the router's touch on
/// every signed-in request: with a client sending every `PRESENCE_HEARTBEAT_MS`, two writes are at most
/// this plus a heartbeat apart, under `PRESENCE_TTL_MS`, so a friend never flickers offline.
pub const PRESENCE_TOUCH_EVERY_MS: i64 = 30_000;
const _: () = assert!(PRESENCE_TOUCH_EVERY_MS + PRESENCE_HEARTBEAT_MS < PRESENCE_TTL_MS);
/// B49: how long a challenge, and the room it opened, stays open unanswered.
pub const CHALLENGE_TTL_MS: i64 = 120_000;
/// B50: how far behind the live game a watcher's view runs, so a watcher cannot coach the moment.
pub const SPECTATE_DELAY_MS: i64 = 5_000;
/// B50: watchers one live match may hold at once.
pub const SPECTATORS_PER_MATCH: usize = 8;
/// R2990001: the emoji in a watcher's emote hand, dealt from the match seed and the watcher's account, with
/// no voice line.
pub const SPECTATOR_EMOTE_HAND_SIZE: usize = 5;
/// R2990002: the least time between two of one watcher's emotes, twice a player's (`EMOTE_COOLDOWN_MS`),
/// so the sidelines never drown out the players.
pub const SPECTATOR_EMOTE_COOLDOWN_MS: i64 = 3_000;
/// R2990002: the rolling window `SPECTATOR_EMOTE_WINDOW_MAX` counts a watcher's emotes in.
pub const SPECTATOR_EMOTE_WINDOW_MS: i64 = 30_000;
/// R2990002: the most emotes one watcher sends in `SPECTATOR_EMOTE_WINDOW_MS`.
pub const SPECTATOR_EMOTE_WINDOW_MAX: usize = 3;
/// B53: a chat message's longest body, in characters after trimming (`chat_messages`' check).
pub const CHAT_MAX_CHARS: usize = 500;
/// B53: chat messages one account may send in a minute; the next is 429.
pub const CHAT_MESSAGES_PER_MINUTE: usize = 20;
/// B53: how long a chat message is kept before the purge deletes it, and its reports with it.
pub const CHAT_RETENTION_DAYS: i64 = 30;
/// B53: the messages one page of `GET /api/chat/:friendId` holds, newest last.
pub const CHAT_PAGE: i64 = 50;
/// How far into the future a chat cursor timestamp may reach before it is refused as malformed: a day
/// tolerates client clock drift, and a later one is refused before Postgres's `to_timestamp` errors.
pub const CHAT_CURSOR_FUTURE_MAX_MS: i64 = MS_PER_DAY;
/// B52: the most shares one `GET /api/replays/shared` lists, newest first, bounded as `MAX_FRIENDS` and
/// `CHAT_PAGE`.
pub const SHARED_REPLAYS_LIST_MAX: i64 = 50;
/// R3732000: the most opponents `GET /api/friends/recent` lists, newest first: a screen of rows.
pub const RECENT_OPPONENTS_MAX: usize = 20;
/// R3732000: the games a page of `GET /api/friends/recent`'s read holds, all of them games between people
/// (R8805000).
pub const RECENT_OPPONENTS_SCAN: i64 = 50;
/// R3732000: the most such pages it reads.
pub const RECENT_OPPONENTS_MAX_PAGES: usize = 4;
/// R8805000: how far that read looks, in each seat's newest finished matches below its cursor, ranked and
/// bot-driven ones included (then left out). A day of arena games (`BOT_ARENA_GAMES_PER_DAY`, the seat a
/// coin) for the 90 days a match's moves are kept (`MATCH_ACTION_RETENTION_DAYS`) is about 9,000 a seat.
pub const RECENT_OPPONENTS_LOOKBACK: i64 = 10_000;
/// B58: how often an open chat panel rereads its conversation while the tab's `/ws/social` is down
/// (R3214000).
pub const CHAT_POLL_MS: i64 = 4_000;
/// §9.4: how often a signed-in client rereads its unread counts and challenges: a challenge lives
/// `CHALLENGE_TTL_MS`, so this shows one within a twelfth of its life. Only while `/ws/social` is down
/// (R3214000).
pub const SOCIAL_POLL_MS: i64 = 10_000;
/// R3214000: how often an open `/ws/social` rechecks its session as the upgrade did (token, profile, §9.4's
/// gate), so a session the provider ended (R194) or an account banned while open is cut off within one
/// window. No longer than `AUTH_SESSION_LIVE_CACHE_SECONDS`. Server-only.
pub const SOCIAL_SESSION_CHECK_SECONDS: i64 = AUTH_SESSION_LIVE_CACHE_SECONDS;
const _: () = assert!(SOCIAL_SESSION_CHECK_SECONDS <= AUTH_SESSION_LIVE_CACHE_SECONDS);
/// R3214000: the `/ws/social` sockets one account may hold, one per signed-in tab; the next is refused with
/// 4403 "too many open tabs". Five: a person seldom keeps more tabs open, and a tab past it still polls.
/// Server-only.
pub const SOCIAL_SOCKETS_PER_ACCOUNT: usize = 5;
const _: () = assert!(SOCIAL_SOCKETS_PER_ACCOUNT <= WS_MAX_CONNECTIONS_PER_ACCOUNT);
/// R9530000: how many `social` frames are read at once behind the changes that owe them (`social::live`).
/// Four: one slow read holds up no other, and each holds one of the pool's connections
/// (`POOL_MAX_DEFAULT` unless `DATABASE_POOL_MAX` says more, never under `POOL_MAX_FLOOR`), so requests
/// keep some. Server-only.
pub const SOCIAL_READS_AT_ONCE: usize = 4;
const _: () = assert!(SOCIAL_READS_AT_ONCE < POOL_MAX_FLOOR as usize);
/// §9.5, §9.8: challenges one account may send in an hour; the next is 429. Each opens a room and a toast
/// on the friend's screen, so this bounds a create-and-cancel loop at one every two minutes, a challenge's
/// whole life.
pub const CHALLENGES_PER_HOUR: usize = 30;
/// R4391000: replay shares one account may make in an hour, every attempt counted; the next is 429. A
/// share tells the friend (a feed row, a toast), so thirty bounds a loop as `CHALLENGES_PER_HOUR` does.
/// Server-only.
pub const REPLAY_SHARES_PER_HOUR: usize = 30;
/// R6910000: finished runs one account may report in an hour, every attempt counted; the next is 429. A
/// run takes minutes, so six (one a ten minutes, two back to back among them) leaves honest play alone
/// while a post loop adds a few rows an hour, not thousands. Server-only.
pub const RUN_FINISHES_PER_HOUR: usize = 6;
// NOT IN SPEC: how often the challenge sweeper deletes lapsed challenges, which no read lists.
pub const CHALLENGE_SWEEP_INTERVAL_SECONDS: i64 = 10;
// ---- Notifications: the in-game feed kept until read ----
/// R4039000: the feed's rows one account keeps; one more deletes its oldest past this. Server-only.
pub const NOTIFICATIONS_KEEP: i64 = 100;
/// R4039000: how old a feed row gets before the daily sweep deletes it, read or not: a daily game's longest
/// time per move is two weeks. Server-only.
pub const NOTIFICATIONS_KEEP_DAYS: i64 = 30;
/// R4039000: the rows `GET /api/notifications` answers when it names no `limit`. Server-only.
pub const NOTIFICATIONS_PAGE: i64 = 20;
/// R4039000: the most rows one `GET /api/notifications` answers; a larger `limit` is 400. Server-only.
pub const NOTIFICATIONS_PAGE_MAX: i64 = 50;
const _: () =
    assert!(NOTIFICATIONS_PAGE <= NOTIFICATIONS_PAGE_MAX && NOTIFICATIONS_PAGE_MAX <= NOTIFICATIONS_KEEP);
// ---- Duos co-op ----
// SPEC S6: the Duos co-op rooms and their four-seat actor (`src/duos/`); all but `DUOS_AI_BUDGET` are
// exported to `serverConfig.ts`.

// S6, B38, B2, B36: the co-op match's clocks and its AI's pace are `jackioh_shared::host::duos`'s.
pub use jackioh_shared::config::{
    DUOS_AI_STEP_DELAY_MS, DUOS_MULLIGAN_CLOCK_MS, DUOS_PROMPT_CLOCK_MS, DUOS_ROUND_CLOCK_MS,
};
// R2575000, R6467000: the search budget of each AI-played Duos seat (`duos::actor`, cut short at
// `BOT_DECISION_DEADLINE_MS`) is `jackioh_ai`'s, the one the Duos gate plays at. No client reads it.
pub use jackioh_ai::DUOS_AI_BUDGET;
/// S6, B34: how long an unjoined co-op room stays open.
pub const DUOS_ROOM_TTL_MS: i64 = 600_000;
/// S6, B39: the pings one seat may send inside `PING_RATE_WINDOW_MS`; the rest are dropped silently.
pub const PING_RATE_LIMIT: usize = 5;
/// S6, B39: the sliding window `PING_RATE_LIMIT` is counted over.
pub const PING_RATE_WINDOW_MS: i64 = 3_000;
/// S6, B64: how long the board marks a pinged card.
pub const PING_SHOW_MS: i64 = 2_500;

// ---- Battlegrounds (SPEC §18) ----

/// R9256001: also what the dev route's bots play at.
pub use jackioh_shared::config::BG_TAKEOVER_STRENGTH;
/// R9256002: how long a live game goes unsaved before the sweep resumes it: longer than any phase, a slow lobby's
/// shop too (R9258001), at whose end the server playing it saves, by one more pass of the sweep.
pub const BG_RESUME_AFTER_MS: i64 = ((jackioh_run::config::BG_SHOP_SECONDS_MAX
    + jackioh_run::config::BG_AUGMENT_SECONDS) as i64
    * jackioh_run::config::BG_SHOP_SLOW_PERCENT as i64
    / jackioh_engine::config::PERCENT as i64
    + MATCH_REAPER_INTERVAL_SECONDS)
    * MS_PER_SECOND;
/// R9258000: how long a custom lobby stays open after its last change, a room code's time.
pub const BG_LOBBY_TTL_MS: i64 = ROOM_CODE_TTL_SECONDS * MS_PER_SECOND;
/// R9258000: a custom lobby's link, before its code.
pub const BG_LOBBY_PATH: &str = "/battlegrounds/lobby/";
/// R9258005: the live Battlegrounds games there may be at once, of every kind.
pub const BG_LIVE_GAMES_MAX: i64 = 50;
/// R10417003: the visitors that may be in games at once, of every kind, device accounts and signed-up accounts not
/// active yet (R10639000): a class, and few enough that they never fill Battlegrounds alone.
pub const DEVICE_ACCOUNTS_IN_GAMES_MAX: usize = 40;
const _: () = assert!((DEVICE_ACCOUNTS_IN_GAMES_MAX as i64) < BG_LIVE_GAMES_MAX);
/// R10639000: of those, the ones one network (R190) may have in games at once: a quarter, so no fewer than four
/// networks fill the places, and one still has five games between its own visitors.
pub const VISITORS_PER_NETWORK_IN_GAMES_MAX: usize = 10;
const _: () = assert!(VISITORS_PER_NETWORK_IN_GAMES_MAX < DEVICE_ACCOUNTS_IN_GAMES_MAX);
/// R10639000: how long the server remembers the network of a visitor who holds no seat and sends nothing, in ms.
pub const VISITOR_NETWORK_KEEP_MS: i64 = 10 * MS_PER_MINUTE;
/// R9265002: a seat's actions a second on `/ws/battlegrounds`, in place of `MATCH_ACTIONS_PER_SECOND`.
pub const BG_ACTIONS_PER_SECOND: usize = 10;
/// R10375004: a seat's actions a second in a match of Jlore Jlards, in place of `MATCH_ACTIONS_PER_SECOND`: a turn
/// of queued moves sent one after another as the turn starts.
pub const JLARDS_ACTIONS_PER_SECOND: usize = 20;
/// How many of a seat's latest accepted nonces its actor knows again: over six seconds of the fastest seat's.
pub const BG_NONCES_KEPT: usize = 64;
/// R9257003: the rows a page of the leaderboard holds.
pub const BG_BOARD_PAGE: usize = 50;
/// R9259004: the games a page of a person's own history holds.
pub const BG_HISTORY_PAGE: usize = 20;
/// R9259003: how many more ranked games a patch counts before its public statistics move at all.
pub const BG_STATS_PUBLISH_GAMES: i64 = 25;
/// R9259003: how many more people's seats a row of them needs to move with the others.
pub const BG_STATS_PUBLISH_SEATS: i64 = 20;

// ---- The collection economy (SPEC §14) ----
// PUBLIC: the client reads prices, pity counters, bars, tracks and quests from these, so every one is
// exported to `serverConfig.ts` by `tests/export_config.rs` (CLAUDE.md rules 7, 9). SPEC §14's table lists
// every constant. Every drop is a tiered roll on a weight table (R1339000); the simulation in
// `crates/shared/src/economy/math.rs` only reports what pity adds (R1339001).

// The rolls' numbers (drop tables, pity, token bars, cosmetic packs, track curve) are
// `jackioh_shared::config`'s.
pub use jackioh_shared::config::{
    BUNDLE_PRICE_PERCENT, CARD_TIER_WEIGHTS, CARD_TOKEN_BAR_SIZE, CHASE_SHARD_PACKS,
    COSMETIC_PACK_FLOOR_RARITY, COSMETIC_PACK_SLOTS, COSMETIC_PRICES_JLORE, COSMETIC_TIER_WEIGHTS,
    COSMETIC_TOKEN_BAR_SIZE_EPIC, COSMETIC_TOKEN_BAR_SIZE_LEGENDARY, COSMETIC_TOKEN_BAR_SIZE_PACK,
    COSMETIC_TOKEN_BAR_SIZE_RARE, COSMETIC_TOKEN_CYCLE, CosmeticPrices, CosmeticTokenStep,
    FEATURED_PERIOD_DAYS, GLOBAL_COSMETIC_FLOOR_RARITY, GLOBAL_COSMETIC_ROLL_WEIGHT, GLOBAL_PACK_NAME,
    LEVEL_SKIP_WEIGHT, OFFER_SAMPLE_PERCENT_SCALE, PACK_FLOOR_RARITY, PACK_FLOORED_SLOT, PACK_SLOTS,
    PACK_UNOWNED_WEIGHTS, PITY_EPIC_PACKS, PITY_LEGENDARY_PACKS, PITY_MYTHIC_PACKS,
    PLAYER_SETTINGS_TEXT_MAX_LENGTH, PackUnownedWeights, RarityPoints, SET_TRACK_XP_PER_LEVEL,
    TIER_WEIGHT_TOTAL, TierWeights, VERSION_OFFER_MIN_CARDS, VERSION_OFFER_MIN_PER_SET,
};
// What a game pays and how a quest moves (Jlore and XP rates, daily cap, track levels, quest rhythm, the day)
// are `jackioh_shared::config`'s.
pub use jackioh_shared::config::{
    FLEET_TRACK_DECK_SHARE, FLEET_TRACK_LEVELS, FLEET_TRACK_NEXT_REWARDS_SHOWN, FLEET_TRACK_XP_DAILY_MAX,
    FLEET_TRACK_XP_PER_LAUNCH, FLEET_TRACK_XP_PER_LEVEL, FLEET_TRACK_XP_PER_PIECE_FUSED,
    FLEET_TRACK_XP_PER_STINKYSCAPE_PLAY, FLEET_TRACK_XP_STINKYSCAPE_WIN, HALL_OF_FAME_REWARD_SOLVES,
    JLORE_CONQUEST_LOSS, JLORE_CONQUEST_WIN, JLORE_COOP_LOSS, JLORE_COOP_WIN, JLORE_GAMES_DAILY_CAP,
    JLORE_LADDER_LOSS, JLORE_LADDER_WIN, JLORE_PRACTICE_LOSS, JLORE_PRACTICE_WIN, JLORE_UNRANKED_LOSS,
    JLORE_UNRANKED_WIN, QUEST_JLORE_MAX, QUEST_JLORE_MIN, QUEST_MAX_HELD, QUEST_REPLACES_PER_DAY,
    QUEST_XP_PER_JLORE, SET_TRACK_FIRST_LEVEL, SET_TRACK_LEVELS, SET_TRACK_UNLOCK_LEVEL, XP_COOP_SCALE,
    XP_GAME_CAP, XP_LADDER_TARGET_MEAN, XP_PER_ACTION, XP_PRACTICE_SCALE, XP_WIN_BONUS,
};
/// §14.3: the Jlore a card pack costs, five ladder wins.
pub const PACK_PRICE_JLORE: i32 = 100;
/// §14.6, R10042000: the Jlore a cosmetic pack costs, twenty ladder games at an even win rate.
pub const COSMETIC_PACK_PRICE_JLORE: i32 = 300;
// §14.6: a Mythic by name stays cheaper than the bought packs that fill the Chase Shard bar.
const _: () = assert!(COSMETIC_PRICES_JLORE.mythic < CHASE_SHARD_PACKS * COSMETIC_PACK_PRICE_JLORE as i64);
/// §14.3, R3212000: the most packs one `POST /api/packs/open-all` request opens (R7052000's
/// batch): each pack writes about seven ledger rows carrying its opening's log (tens of KB), so
/// twenty keeps one statement to a few MB. The client opens every held pack by sending one request
/// per batch. Exported.
pub const PACKS_OPEN_ALL_BATCH: usize = 20;
/// §14.3, R5817000: the most packs of one kind one `POST /api/packs/buy` takes: a full buy costs that many prices, opened in several Open-all requests (R7052000). Exported.
pub const PACKS_BUY_MAX: usize = 100;
/// §14.14, R3013000: the total plays of one card from hand, in games that pay rewards, reaching each
/// proficiency level, lowest first: the first in a game or two, the last a season's commitment to one
/// card. Level n unlocks stamp n (R3013001).
pub const PROFICIENCY_LEVEL_PLAYS: [i64; 5] = [3, 15, 40, 100, 200];
/// §14.14, R3013000: a card's proficiency levels, one stamp each (R3013001).
pub const PROFICIENCY_LEVELS: usize = PROFICIENCY_LEVEL_PLAYS.len();
/// §14.8: how long a practice seed waits to be claimed, in seconds: outlasts any game without holding seeds.
pub const PRACTICE_SEED_TTL_SECONDS: i64 = 3600;
/// §14.11, R2124000: hours a spend's idempotency key and its answer are kept before the retention loop sweeps
/// them: a day outlasts any retry after a slow answer (`API_REQUEST_TIMEOUT_SECONDS`) and keeps the table
/// to a day of spends.
pub const IDEMPOTENCY_KEY_TTL_HOURS: i64 = 24;
/// §14.11, R2378000: how many of one account's economy requests run at once: its spends and the other
/// routes that write under its economy lock (card picks, practice seeds, a quest replaced). One sent while
/// they run waits holding no database connection, so a burst of presses cannot hold the pool's
/// connections waiting on the account's economy lock.
pub const ECONOMY_SPENDS_RUNNING_MAX: usize = 1;
/// §14.11, R2378000: how many of one account's economy requests may wait behind the running ones; one
/// past it is refused at once with 429 and writes nothing. Four cover a person's tabs and devices.
pub const ECONOMY_SPENDS_WAITING_MAX: usize = 4;
/// §14.11, R2378000: the wait a spend refused past `ECONOMY_SPENDS_WAITING_MAX` states (`retryAfterMs`,
/// R192).
pub const SPEND_BUSY_RETRY_AFTER_MS: i64 = 1_000;
/// §14.8, R1483000, R3500001: how many practice seeds an account holds at once, each unclaimed or claimed
/// and not yet settled, within `PRACTICE_SEED_TTL_SECONDS`; a request past it issues nothing. Bounds the
/// account's place in the claim queue (`PRACTICE_VERIFY_CONCURRENCY`): a claim waiting for its check keeps
/// its place.
pub const PRACTICE_SEEDS_OPEN_MAX: i64 = 3;
/// §14.8: how many practice claims the server verifies at once, each a fold of the game's log off the
/// runtime (`economy::practice`, R2560000); a claim past it waits, and none is dropped. Two keep the
/// blocking pool free for the live matches' folds.
pub const PRACTICE_VERIFY_CONCURRENCY: usize = 2;
/// §14.8, R1688000: how many times the server tries a passed practice claim's pay (rewards and last board,
/// one transaction) before it answers an error. A failed try pays nothing and the next pays once; the seed
/// stays burned (R1303001). Three outlast a store blip, as R1437's do.
pub const PRACTICE_PAY_ATTEMPTS: usize = 3;
/// §14.8, R1688000: the wait before the second try at a claim's pay, doubled before each later one.
pub const PRACTICE_PAY_BACKOFF_MS: i64 = 250;
/// §14.8, R2422000: how long a practice claim may stay unsettled (neither paid nor refused) after it burned
/// its seed before the retention loop settles it: a claim whose pay tries all failed, or whose server
/// stopped under it. Well past a live settle, so the sweep seldom meets a claim one is still working on,
/// and it skips one it does (R3500001).
pub const PRACTICE_SETTLE_GRACE_SECONDS: i64 = 10 * 60;

// ---- Economy (SPEC §14) ----

/// §14.12: the server's switch for the economy (R1310000): finished games pay (R1302006), quests arrive
/// (R1304002) and the client prints a full art only on its owner's copies (R1313000). Exported.
pub const ECONOMY_LIVE: bool = true;

// ---- News (SPEC §14.13) ----

/// §14.13, R2875001: how many days a news entry lives after its `postedAt`: past them it leaves
/// `GET /api/news` and its reward can no longer be claimed.
pub const NEWS_TTL_DAYS: i64 = 14;
/// §14.13: the most sentences a news entry's summary holds (`economy::news::parse` refuses more).
pub const NEWS_SUMMARY_MAX_SENTENCES: usize = 2;
/// §14.13, R2875003: the Jlore a news entry's Jlore reward pays, a ladder win's worth (`JLORE_LADDER_WIN`),
/// since patches ship several a day. Exported.
pub const NEWS_REWARD_JLORE: i64 = 20;
/// §14.13, R2875003: the unopened card packs a news entry's card pack reward adds. Exported.
pub const NEWS_REWARD_CARD_PACKS: i64 = 1;
/// §14.13, R2875003: the card tokens a news entry's card token reward adds. Exported.
pub const NEWS_REWARD_CARD_TOKENS: i64 = 1;
/// §14.13, R2875003: the cosmetic tokens of its tier a news entry's cosmetic token reward adds. Exported.
pub const NEWS_REWARD_COSMETIC_TOKENS: i64 = 1;
/// §14.13, R2875003: the unopened cosmetic packs a news entry's cosmetic pack reward adds. Exported.
pub const NEWS_REWARD_COSMETIC_PACKS: i64 = 1;

/// §14.12, R1310000, R1705002: the starter cards a new account owns on becoming active (R111): the 50
/// cards of the three practice presets, so a new account can queue any of them. `seed-catalog` writes them
/// to `app.settings.starter_cards`, which migration 0050's launch grant reads (0055 adds eleven and grants
/// them to every active account). Exported.
pub const STARTER_CARDS: &[&str] = &[
    "core-001", "core-002", "core-003", "core-004", "core-005", "core-008", "core-009", "core-010",
    "core-011", "core-012", "core-013", "core-014", "core-015", "core-016", "core-019", "core-020",
    "core-025", "core-030", "core-031", "core-032", "core-034", "core-035", "core-036", "core-037",
    "core-041", "core-043", "core-044", "core-045", "core-047", "core-049", "core-053", "core-054",
    "core-056", "core-058", "core-061", "core-063", "core-066", "core-067", "core-068", "core-069",
    "core-070", "core-072", "core-073", "core-074", "core-077", "core-080", "core-081", "core-088",
    "core-089", "core-091",
];

/// R10418000: the ready-made decks, by id: what Practice offers and what anyone may bring to Casual, a visitor
/// with no saved deck among them. `DECK_SIZE` distinct starter cards each, cheapest first; the client has their
/// names (`apps/web/src/practice/decks.ts`).
#[rustfmt::skip]
pub const READY_DECKS: &[(&str, &[&str])] = &[
    (
        "humans",
        &[
            "core-004", "core-005", "core-008", "core-011", "core-015", "core-081", "core-003", "core-001",
            "core-016", "core-020", "core-045", "core-061", "core-069", "core-077", "core-030", "core-002",
            "core-091", "core-073", "core-013", "core-019", "core-053", "core-047", "core-025", "core-054",
            "core-066",
        ],
    ),
    (
        "blitz",
        &[
            "core-010", "core-004", "core-008", "core-011", "core-015", "core-035", "core-044", "core-063",
            "core-031", "core-074", "core-012", "core-020", "core-032", "core-045", "core-056", "core-058",
            "core-068", "core-080", "core-002", "core-013", "core-070", "core-089", "core-014", "core-025",
            "core-054",
        ],
    ),
    (
        "fortress",
        &[
            "core-005", "core-035", "core-036", "core-041", "core-044", "core-067", "core-003", "core-072",
            "core-009", "core-016", "core-030", "core-037", "core-056", "core-073", "core-013", "core-019",
            "core-047", "core-049", "core-053", "core-088", "core-034", "core-043", "core-025", "core-054",
            "core-066",
        ],
    ),
];

// ---- Dev accounts (SPEC §14.10) ----

/// §14.10, R1300000: the environment variable listing the dev accounts, comma-separated profile ids
/// (`env.rs` reads it at boot, `seed-catalog` for R1300001's exemption). A name, never exported: the
/// client learns only whether its own caller is one (`isDev`).
pub const DEV_PROFILE_IDS: &str = "DEV_PROFILE_IDS";
/// §14.10, R3074000: the environment variable for the dev dashboard's strict mode, `on` or `off`, unset
/// meaning `on`. Strict, a hand-set rating is off the public ladder until reset (R3074001); neither asks for a
/// two-step code (R9324009). Production leaves it unset; staging and E2E set `off`.
pub const DEV_STRICT: &str = "DEV_STRICT";
/// §14.10, R3074000: the most Jlore one `POST /api/dev/jlore` gives. Exported.
pub const DEV_JLORE_PER_REQUEST_MAX: i64 = 1_000_000;
/// §14.10, R3074000: the most XP one `POST /api/dev/xp` gives a track. Exported.
pub const DEV_XP_PER_REQUEST_MAX: i64 = 1_000_000;
/// §14.10, R3074001: the lowest rating a dev account may hand-set itself on a ladder. Exported.
pub const DEV_RATING_MIN: f64 = 100.0;
/// §14.10, R3074001: the highest rating a dev account may hand-set itself on a ladder, past every bot's
/// (`SKILL_ELO_TABLE`). Exported.
pub const DEV_RATING_MAX: f64 = 3000.0;
/// §14.10, R3074000: the page size of `GET /api/admin/audit`, newest first, `nextBeforeId` naming the cursor.
pub const ADMIN_AUDIT_PAGE: i64 = 200;
/// §14.10, R6080000: the most accounts `GET /api/admin/players?name=` answers; never paged.
pub const ADMIN_PLAYERS_PAGE: i64 = 25;
/// §14.10, R6080000: the page size of `GET /api/admin/players/:profileId/matches`.
pub const ADMIN_PLAYER_MATCHES_PAGE: i64 = 25;
/// §14.10, R6080000: the shortest base the player search takes, a username's own floor.
pub const ADMIN_PLAYERS_NAME_MIN_LENGTH: usize = USERNAME_MIN_LENGTH;
/// §14.10, R6024000: a dev's reads of one match from one seat, live or replay, write one audit row in this
/// window, not one per poll. Server-only.
pub const ADMIN_GAME_AUDIT_WINDOW_MS: i64 = MS_PER_HOUR;
/// §14.13, R3074003: the newest posts `GET /api/admin/news` answers, taken down or not.
pub const NEWS_POSTS_PAGE: i64 = 100;
/// §14.13, R3074003: the most characters a post's title holds. Exported.
pub const NEWS_POST_TITLE_MAX_CHARS: usize = 80;
/// §14.13, R3074003: the most characters a post's summary holds. Exported.
pub const NEWS_POST_SUMMARY_MAX_CHARS: usize = 400;

// ---- The dashboard's figures by day (§14.10, R6026000; issue #6026, `admin::daily`) ----

/// R6026000: how often the server rebuilds the open days' rows while awake; it builds them at boot too.
pub const ADMIN_DAILY_BUILD_INTERVAL_SECONDS: i64 = 3600;
/// R6026000: the UTC days each build rebuilds, today and the ones before it; an older row is final.
pub const ADMIN_DAILY_OPEN_DAYS: i64 = 2;
/// R6026000: the most older days a boot builds that no pass built (a day with no figures), newest first; the
/// rest wait for a later boot, so a fresh database does not build `ADMIN_DAILY_DAYS_MAX` days at once.
pub const ADMIN_DAILY_BACKFILL_MAX: usize = 7;
/// R6026000: the most days `GET /api/admin/stats/daily` answers (its default), and how far back a rebuild
/// reaches, today included.
pub const ADMIN_DAILY_DAYS_MAX: i64 = 90;
/// R6026000: each cohort a day follows: the accounts created this many days before it, and how many played.
pub const ADMIN_DAILY_COHORT_DAYS: [i64; 3] = [1, 7, 30];
/// R9833000: the spans, in days, over which the summary counts the people last seen.
pub const DASHBOARD_SEEN_DAYS: [i64; 3] = [1, 7, 30];
/// R9898000: the most accounts the summary lists.
pub const DASHBOARD_ACCOUNTS_MAX: i64 = 200;
/// R6026000: the percentile each time figure's middle is, by nearest rank.
pub const ADMIN_DAILY_MEDIAN_PERCENT: i64 = 50;
/// R6026000: the percentile each time figure's high end is, by nearest rank.
pub const ADMIN_DAILY_HIGH_PERCENT: i64 = 90;
/// R6081000: the minutes between samples of who is on, each counted as sampled.
pub const ADMIN_PEAKS_SAMPLE_MINUTES: i64 = 1;

// ---- The match actor's speed ----
// `tests/actor/perf.rs`, daily: bot-against-bot matches on the in-memory store. No R-row; never exported.

/// The matches the daily perf test plays at once.
pub const SERVER_PERF_MATCHES: usize = 16;
/// The matches the per-pull-request smoke test plays at once, so the harness keeps working.
pub const SERVER_PERF_SMOKE_MATCHES: usize = 2;
/// The worker threads of the perf tests' runtime: a GitHub runner's four vCPUs.
pub const SERVER_PERF_WORKER_THREADS: usize = 4;
/// The most actions a perf match takes before its test fails it as a stall (golden's `STEP_CAP`, §13.1).
pub const SERVER_PERF_ACTION_CAP: usize = 3_000;
/// The most the median action may take, in ms, from `submit` to its answer, at `cargo test`'s profile: 5x
/// the worst of eleven medians (88.6 to 98.75 ms on a 4-vCPU runner), rounded up. The in-memory store
/// takes one lock (`db/fake.rs`), so matches queue.
pub const SERVER_PERF_BROADCAST_MS_BUDGET: f64 = 500.0;
/// The fewest matches per second the actor must finish at `cargo test`'s profile: the least of the same
/// eleven runs divided by 5, rounded down.
pub const SERVER_PERF_MATCHES_PER_SECOND_FLOOR: f64 = 0.17;

// ---- Daily games (SPEC §9.13): the sweep, the player mail and Web Push ----
// The clock's and the notification decision's numbers are `jackioh_shared::config`'s.

pub use jackioh_shared::config::{
    DAILY_CHALLENGE_TTL_DAYS, DAILY_EMAIL_MIN_GAP_HOURS, DAILY_MAX_ACTIVE_GAMES, DAILY_RECENT_FINISHED,
    DAILY_REMINDER_HOURS, DAILY_SEEK_TTL_DAYS, DAILY_TIME_PER_MOVE_DAYS, DAILY_URGENT_HOURS, MS_PER_HOUR,
    MS_PER_MINUTE,
};

/// §9.13: how often, in minutes, the daily sweep ends the games whose move ran out, lapses old challenges
/// and seeks and sends the emails and pushes due, while the server is awake. The Worker's hourly cron
/// (`apps/edge`'s `DAILY_SWEEP_CRON`) wakes it when something is due (R4691000, `DAILY_NEXT_PATH`).
pub const DAILY_SWEEP_MINUTES: u64 = 60;
/// §9.13: the route the Worker's cron posts the sweep to; outside `/api`, so the Worker's public `fetch`
/// never forwards it.
pub const DAILY_SWEEP_PATH: &str = "/daily-sweep";
/// R4691002: how long a shipped patch's catalog (`GET /api/catalog/:version`, R388) may be kept by a
/// browser and the Worker's edge cache, which then answers a repeat read without the server. A shipped
/// version never reopens; a day bounds what a rename of them all (#1371) would leave stale unpurged.
pub const CATALOG_SNAPSHOT_MAX_AGE_SECONDS: i64 = 86_400;
/// R4691000: the route the Worker asks, as the server goes to sleep, when a sweep next has something due
/// (`daily::notify::next_due`); outside `/api`.
pub const DAILY_NEXT_PATH: &str = "/daily-next";
/// R9833000: the route the Worker asks for the staff dashboard's summary (`admin::daily::summary_route`), as
/// the server goes to sleep and after the daily wake; outside `/api`.
pub const DASHBOARD_SUMMARY_PATH: &str = "/dashboard-summary";
/// §9.13: how many times a request ends a game on time when another request moved first and its log row
/// clashed (R3727000), before it answers what it read.
pub const DAILY_SETTLE_ATTEMPTS: usize = 3;
/// §9.13: Resend's send endpoint for the "your move" emails (`daily::notify`), under the player mail's own
/// key (`PLAYER_RESEND_API_KEY`), never the operators' alert key.
pub const PLAYER_EMAIL_API_URL: &str = "https://api.resend.com/emails";
/// §9.13: who a "your move" email is from.
pub const PLAYER_EMAIL_FROM: &str = "JackiOh <no-reply@jackioh.com>";
/// §9.13: how long, in ms, a send to Resend may take before it is given up; the next sweep tries again,
/// since nothing was marked sent.
pub const PLAYER_EMAIL_TIMEOUT_MS: u64 = 10_000;
/// §9.13: the most "your move" emails the server sends in one UTC day, across every account, the sweep's
/// and the after-move queue's together, counted in the store (migration 0092's `daily_email_days`) so a
/// restart starts none afresh. Half of Resend's free plan's 100 a day, leaving the rest to the sign-in,
/// password-reset and alert mail of the same account. Past it push still goes.
pub const DAILY_PLAYER_EMAILS_PER_DAY: i32 = 50;
/// §9.13: how many profiles wait for the notifier's task (`daily::notify::NotifyQueue`) before a new one
/// is dropped; the next sweep decides for it, since nothing unsent is ever marked sent.
pub const DAILY_NOTIFY_QUEUE: usize = 256;
/// R8852000: how many tellings wait (`daily::told::ToldQueue`) before a request does its own.
pub const DAILY_TOLD_QUEUE: usize = 256;
/// RFC 8030's `TTL`: how long, in seconds, a push service keeps a "your move" push for an offline device.
pub const PUSH_TTL_SECONDS: u64 = 86_400;
/// How long a send to a push service may take, in milliseconds.
pub const PUSH_TIMEOUT_MS: u64 = 10_000;
/// §9.13: the whole per-account push fan-out's backstop, in milliseconds. Every send already stops
/// at `PUSH_TIMEOUT_MS` and runs concurrently with the account's other sends, so this only bounds
/// the sweep against a host that hangs past its own timeout. Never shorter than `PUSH_TIMEOUT_MS`,
/// or sends still allowed to finish would be cut off.
pub const PUSH_ACCOUNT_DEADLINE_MS: u64 = PUSH_TIMEOUT_MS + 5_000;
/// RFC 8292's `sub`: how a push service reaches the operators.
pub const VAPID_SUBJECT: &str = "mailto:no-reply@jackioh.com";
/// RFC 8292: how long one VAPID token is good for, in seconds (the RFC caps it at 24 hours).
pub const VAPID_TOKEN_SECONDS: i64 = 43_200;
/// §9.8: the most devices one account keeps push subscriptions for; a new one past it replaces the oldest.
pub const PUSH_MAX_DEVICES: usize = 10;
/// §9.8: the longest push endpoint or key the server keeps, in characters.
pub const PUSH_FIELD_MAX_LENGTH: usize = 2048;
/// §9.8, §9.13: the browsers' push services, the only hosts (or subdomains, over https on the default
/// port) a subscription's endpoint may name, so the server's pushes reach nothing else.
pub const PUSH_SERVICE_HOSTS: [&str; 5] = [
    "fcm.googleapis.com",
    "android.googleapis.com",
    "push.services.mozilla.com",
    "push.apple.com",
    "notify.windows.com",
];

// #5717: a live game's seed and checkpoints, sealed at rest (`seal.rs`, R5717000)

/// `ENGINE_SECRET_KEY`: an AES-256 key.
pub const ENGINE_KEY_BYTES: usize = 32;
/// A sealed value's key id (`seal::key_id`); a clash between held keys is refused.
pub const SEALED_KEY_ID_BYTES: usize = 4;

// ---- The Bot API (SPEC §9.14, issue #7858) ----

/// R7858001: the Bot API's switch, on since part 8 (#7865): turned off, no token is minted or accepted and
/// the client draws none of it.
pub const BOT_API_LIVE: bool = true;
/// R7858003: the most live (not revoked, not expired) tokens one account holds.
pub const BOT_TOKENS_MAX: usize = 5;
/// R7858003: the longest a token may live, in days.
pub const BOT_TOKEN_MAX_DAYS: i64 = 90;
/// R7858003: how old an account must be, in days, before it mints a token.
pub const BOT_ACCOUNT_MIN_AGE_DAYS: i64 = 7;
/// R7858005: one token's requests a minute, counted with its account's `API_REQUESTS_PER_MINUTE`.
pub const BOT_REQUESTS_PER_MINUTE: usize = 120;
/// R7858001: every refused token's answer is padded to this long, as R107's codes are.
pub const BOT_AUTH_RESPONSE_FLOOR_MS: i64 = 250;
/// How often, at most, a token's `last_used_at` and `last_ip_hash` are written, in ms.
pub const BOT_TOKEN_TOUCH_EVERY_MS: i64 = 60_000;
/// The longest name a token may have, in characters.
pub const BOT_TOKEN_NAME_MAX_CHARS: usize = 40;
/// A token's prefix and how many random bytes follow it, hex-encoded.
pub const BOT_TOKEN_PREFIX: &str = "jkb_";
pub const BOT_TOKEN_RANDOM_BYTES: usize = 32;
// SPEC §9.14, Conduct (#7860): a token's standing is `jackioh_shared::bot_conduct`'s, its numbers
// `jackioh_shared::config`'s; a token is minted on probation (`BotStanding::Probation`).
pub use jackioh_shared::config::{
    BOT_ABANDON_BREACH_PERMILLE, BOT_ABANDON_WATCH_PERMILLE, BOT_BREACHES_TO_SUSPEND,
    BOT_CLOCK_TURNS_BREACH_PERMILLE, BOT_CLOCK_TURNS_WATCH_PERMILLE, BOT_CONDUCT_HOUR_MS,
    BOT_CONDUCT_MIN_GAMES, BOT_CONDUCT_MIN_PERSON_GAMES, BOT_CONDUCT_WINDOW_GAMES,
    BOT_EARLY_CONCEDE_BREACH_PERMILLE, BOT_EARLY_CONCEDE_TURN, BOT_EARLY_CONCEDE_WATCH_PERMILLE,
    BOT_GAME_MALFORMED_MAX, BOT_GAME_REFUSED_MAX, BOT_GAME_TOO_FAST_MAX, BOT_HOUR_QUEUE_CHURN_MAX,
    BOT_HOUR_REFUSALS_MAX, BOT_IDLE_TURNS_BREACH_PERMILLE, BOT_IDLE_TURNS_WATCH_PERMILLE,
    BOT_OBJECTION_BREACH_PERMILLE, BOT_OBJECTION_WATCH_PERMILLE, BOT_REFUSED_BREACH_PERMILLE,
    BOT_REFUSED_WATCH_PERMILLE, BOT_STRIKES_TO_REVIEW, BOT_SUSPENSION_BASE_MS, BOT_THROTTLE_CLEAN_GAMES,
    BOT_THROTTLED_GAMES_PER_HOUR, BOT_TOO_FAST_BREACH_PERMILLE, BOT_TOO_FAST_WATCH_PERMILLE,
    BOT_WATCH_OF_LIMIT_PERMILLE,
};
// SPEC §9.14, The qualifier and The Bot Arena (#7861): `jackioh_shared::bot_arena`'s numbers.
pub use jackioh_shared::config::{
    ARENA_LEADERBOARD_SIZE, BOT_ARENA_CONCURRENT_MAX, BOT_ARENA_DAY_MS, BOT_ARENA_GAMES_PER_DAY,
    BOT_ARENA_HOUSE_DEVIATION, BOT_ARENA_PAIR_GAP, BOT_ARENA_WAIT_MS, BOT_QUALIFY_GAMES,
    BOT_QUALIFY_MIN_WINS, BOT_QUALIFY_STRENGTH,
};
// SPEC §9.14, Meeting people and Ranked (#7862): `jackioh_shared::bot_people`'s numbers.
pub use jackioh_shared::config::{BOT_HUMAN_QUEUE_MIN_ARENA_GAMES, BOT_HUMAN_QUEUE_MIN_RATING};
/// R7862007: the Report bot requests one account may send an hour, as `CHALLENGES_PER_HOUR` bounds a
/// challenger: far above any honest use (a report needs a finished game against a bot).
pub const BOT_REPORTS_PER_HOUR: usize = 10;
/// R7860008: how long after a game a person's block of the bot's account counts as objecting to it.
pub const BOT_OBJECTION_WINDOW_MS: i64 = BOT_DAY_MS;
/// R7860018: the most accounts the dashboard's moderation list shows.
pub const ADMIN_MODERATION_PAGE: i64 = 100;
/// A day, in ms, as `BOT_TOKEN_MAX_DAYS` and `BOT_ACCOUNT_MIN_AGE_DAYS` count it.
pub const BOT_DAY_MS: i64 = 86_400_000;
/// R7864000: how long `/api/bot/v1` stays served, in days, once a `/v2` ships (§9.14, The v1 surface).
pub const BOT_API_DEPRECATION_DAYS: i64 = 90;

// ---- Puzzles: the pool, verified attempts and the puzzle rating (SPEC §17.8, §17.9, #8356) ----

/// R8356004: whether the puzzle routes answer and the pool fills; while false every puzzle route is 404 and
/// the pool loop runs nothing, except under `E2E=1`.
pub const PUZZLES_OPEN: bool = true;
/// R8356003: the width of a rating bucket the pool keeps stocked, inside each tier's band.
pub const PUZZLE_POOL_BUCKET_WIDTH: i32 = 100;
/// R8356003: the fewest unretired generated puzzles each bucket of a pooled tier holds before the loop makes
/// more.
pub const PUZZLE_POOL_LOW_WATER: i64 = 20;
/// R8356003: the most puzzles a pooled tier's buckets hold together, past which the loop makes none for it
/// though a bucket is short: the generator reaches some buckets rarely and some never. Four times what stocks
/// six buckets, so a bucket one puzzle in twenty lands in still fills. A tier some account is running out of
/// grows past it (R9411000).
pub const PUZZLE_POOL_TIER_MAX: i64 = 480;
/// R9411000: an account's pick that finds fewer puzzles than this left to it, the picked one among them,
/// marks the tier for the pool's next pass.
pub const PUZZLE_POOL_ACCOUNT_LOW_WATER: i64 = 20;
/// R8356003: puzzles generated at once, each a blocking job: one holds one thread and one solver's memory.
/// What keeps the machine for live play is the pool's quiet check and its rest (R9576000).
pub const PUZZLE_GENERATE_CONCURRENCY: usize = 1;
/// R8356003: the seeds one pass generates for a tier short of its low water or marked (R9411000), kept or
/// refused, before the loop sleeps: the generator cannot aim at a bucket, so a pass never runs until one fills.
pub const PUZZLE_GENERATE_PER_PASS: usize = 6;
/// R8356003: the loop's sleep between passes.
pub const PUZZLE_POOL_PASS_MS: u64 = 60_000;
/// R9576000: the most API requests in the last `PUZZLE_POOL_QUIET_MS` that leave the server quiet enough for
/// the pool to generate; with one more its pass ends. One open tab's polling stays under it.
pub const PUZZLE_POOL_QUIET_REQUESTS_MAX: usize = 5;
/// R9576000: how far back the pool's quiet check counts requests.
pub const PUZZLE_POOL_QUIET_MS: i64 = 5_000;
/// R9576000: after each batch of seeds the pool rests this many times what generating it took, so generation
/// runs at most one part in `1 + PUZZLE_GENERATE_REST_TIMES` of the time.
pub const PUZZLE_GENERATE_REST_TIMES: u32 = 3;
/// R8367001: how far from the starting rating `/api/puzzles/next` looks first for a guest.
pub const PUZZLE_PICK_SPREAD: i32 = 150;
/// R8356000: the candidates one `/api/puzzles/next` puts through the serve check before it answers 503.
pub const PUZZLE_SERVE_TRIES: usize = 5;
/// R8356004: puzzles a guest may ask for in an hour per address hash, and attempts likewise.
pub const PUZZLE_GUEST_PER_HOUR: usize = 30;
/// R8356004: attempts one account may submit in an hour, each a fold off the runtime.
pub const PUZZLE_ATTEMPTS_PER_HOUR: usize = 240;
/// R8356001: the most bytes an attempt's log may take as the JSON it is stored as, about 160 for each of
/// `PUZZLE_LOG_MAX_ACTIONS` actions; a longer one is refused before it is judged.
pub const PUZZLE_LOG_MAX_BYTES: usize = 32_768;
/// R8356001: attempts judged at once, as `PRACTICE_VERIFY_CONCURRENCY` bounds the practice claims.
pub const PUZZLE_VERIFY_CONCURRENCY: usize = 2;
/// R8356001: the least time a counted or rated attempt takes per action of its log. PUBLIC.
pub const PUZZLE_MIN_MS_PER_ACTION: i64 = 400;
/// R8356001: the (account, puzzle) serves this server remembers, to time an attempt by its own clock.
pub const PUZZLE_SERVED_MEMORY_MAX: usize = 20_000;
/// R9315000: the stored puzzles that passed the serve check this server remembers, the oldest dropped: it
/// holds three tiers of `PUZZLE_POOL_TIER_MAX`, three of `PUZZLE_BG_POOL_TIER` and the Dailies' besides. A pool grown past that for players
/// running out (R9411000) drops some, which are checked again.
pub const PUZZLE_CHECKED_MEMORY_MAX: usize = 2_000;
/// R8356002: a player's puzzle rating before their first rated attempt, the ladder's start. PUBLIC.
pub const PUZZLE_PLAYER_START_RATING: f64 = RATING_START;
/// R8356002: a new puzzle's deviation, around the rating its generator gave it.
pub const PUZZLE_START_DEVIATION: f64 = RATING_DEVIATION_START;

/// R9973000: the Battlegrounds puzzles a tier's pool holds before the loop stops making more, a strawman: a seed takes
/// seconds to a minute, and the pick takes the nearest rating however far off, so no rating bucket is kept.
pub const PUZZLE_BG_POOL_TIER: i64 = 60;
/// R9973000: the seeds one pass runs for a tier of Battlegrounds puzzles that is short or marked, a strawman.
pub const PUZZLE_BG_GENERATE_PER_PASS: usize = 2;

// ---- The Daily puzzle (SPEC §17.10, #8357) ----

/// R8357001: how long after its UTC day ends an attempt on a Daily puzzle still counts for that day. PUBLIC.
pub const DAILY_PUZZLE_GRACE_MS: i64 = 60_000;
/// R8357000: the candidates of a day's stream one walk generates for a slot before it gives up; the next
/// request or loop turn goes on.
pub const PUZZLE_DAILY_TRIES: u32 = 6;
/// R8357000: how long `/api/puzzles/daily` waits for a puzzle still being generated before it answers
/// without it.
pub const PUZZLE_DAILY_WAIT_MS: u64 = 5_000;

// ---- Puzzle Rush (SPEC §17.11, #8358) ----

/// R8358001: how long a Rush lasts, from its start to its deadline.
pub const RUSH_DURATION_MS: i64 = 300_000;
/// R8358001: how long after its deadline an answer still arrives in time, for the network.
pub const RUSH_GRACE_MS: i64 = 2_000;
/// R8358001: the strikes that end a Rush.
pub const RUSH_STRIKES: i64 = 3;
/// R8358000: how much higher each puzzle of a Rush aims than the one before.
pub const RUSH_RAMP_STEP: i32 = 40;
/// R8358001: the Rushes one account may start in an hour, each a pick and a serve check.
pub const RUSH_STARTS_PER_HOUR: usize = 30;
/// R8358001: the answers one account may submit to its Rushes in an hour, each a fold off the runtime: one
/// every five seconds, so no honest run meets it.
pub const RUSH_SUBMITS_PER_HOUR: usize = 720;
/// R8358002: the sweep's sleep between passes over abandoned runs.
pub const RUSH_SWEEP_MS: u64 = 60_000;
/// R8358002: how long past its deadline and grace the sweep leaves a run, so an answer that arrived in time is
/// judged and stored first.
pub const RUSH_SWEEP_AFTER_MS: i64 = 60_000;

// ---- Rush battles (SPEC §17.11, #8359) ----

/// R8359001: how long before a battle's puzzles are dealt it is made, so both sides see it coming.
pub const RUSH_BATTLE_COUNTDOWN_MS: i64 = 5_000;
/// R8359001: the most puzzles a battle draws when it is made: one every three seconds, the least time a
/// simulated opponent takes on one, so neither side runs out while the pool holds that many.
pub const RUSH_BATTLE_PUZZLES: usize = 100;
/// R8359003: how often a client reads its battle, or asks the queue again.
pub const RUSH_BATTLE_POLL_MS: i64 = 2_000;
/// R8359003: how long a waiting player may go unheard before the queue drops them: five polls.
pub const RUSH_BATTLE_STALE_MS: i64 = 5 * RUSH_BATTLE_POLL_MS;
/// R8359003: how long a player waits for another before a simulated opponent takes the seat.
pub const RUSH_BATTLE_WAIT_MS: i64 = 15_000;
/// R8359003: the widest battle-rating gap a player who just joined the queue is paired across.
pub const RUSH_BATTLE_START_GAP: f64 = 100.0;
/// R8359003: the widest gap at all, reached at `RUSH_BATTLE_WAIT_MS`.
pub const RUSH_BATTLE_MAX_GAP: f64 = 400.0;

// ---- Puzzle leaderboards (SPEC §17.13, #8362) ----

/// R8362001: the rows of one page of a puzzle leaderboard.
pub const PUZZLE_BOARD_PAGE: usize = 50;
/// R8362000: the rated attempts a player needs before the puzzle rating board lists them.
pub const PUZZLE_BOARD_MIN_RATED: i64 = 20;
/// R8362000: the rated Rush battles a player needs before the battle rating board lists them.
pub const RUSH_BOARD_MIN_BATTLES: i64 = 10;
/// R8362002: how long a read page is answered from memory.
pub const PUZZLE_BOARD_CACHE_TTL_SECONDS: i64 = 60;
/// R8362002: the most pages kept, the oldest dropped first: every board's first pages, and no more however many
/// cursors are asked for.
pub const PUZZLE_BOARD_CACHE_PAGES: usize = 256;

// ---- Device accounts (SPEC §9.4, §9.8, #10417) ----

/// R10417000: a device key's prefix and how many random bytes follow it, hex-encoded.
pub const DEVICE_KEY_PREFIX: &str = "jkd_";
pub const DEVICE_KEY_RANDOM_BYTES: usize = 32;
/// R10417000: the base of a device account's name, `Guest#n`; migration 0148's trigger spells it too.
pub const DEVICE_USERNAME_BASE: &str = "Guest";
/// R10417003: the device accounts one address may make in an hour: three classes on one school network.
pub const DEVICE_ACCOUNTS_PER_ADDRESS_PER_HOUR: usize = 100;
/// R10417004: the days without a request after which a device account is deleted.
pub const DEVICE_ACCOUNT_UNUSED_DAYS: i64 = 30;
/// R10417004: how often, at most, a device account's `last_used_at` is written, in ms.
pub const DEVICE_ACCOUNT_TOUCH_EVERY_MS: i64 = MS_PER_HOUR;
/// R10417002: where a Turnstile token is checked, how long the answer may take, in ms, and the longest token
/// Cloudflare issues, in bytes.
pub const TURNSTILE_VERIFY_URL: &str = "https://challenges.cloudflare.com/turnstile/v0/siteverify";
pub const TURNSTILE_TIMEOUT_MS: u64 = 5_000;
pub const TURNSTILE_TOKEN_MAX_BYTES: usize = 2_048;
