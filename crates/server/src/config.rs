//! The server half of BUILD §2's constants table (SURFACE §11.1): R79 (match lifecycle defaults) and every
//! other server-side number SPEC §9 requires but does not pin down. Nothing else in `crates/server`
//! hard-codes them (CLAUDE.md rule 9). Engine constants (`DECK_SIZE`, `MAX_MANA` ...) are not re-declared:
//! callers import them from `jackioh_engine::config`.
//!
//! `apps/web` reads these through `apps/web/src/wire/serverConfig.ts`, which `tests/export_config.rs`
//! generates from this file (SURFACE §5.1), so they ship to browsers: only public values may live here,
//! never a secret (secrets are environment variables, read by `src/env.rs`).
//!
//! A `SPEC §11 Rnnn` marker is a value §9 leaves open that a ruling records (R104-R112, CLAUDE.md rule 3).
//! Types: durations, epoch-ms quantities and counts compared with store counts are `i64`; lengths, caps
//! and limits on a collection `usize`; game and ladder quantities `i32`; ratings and Glicko numbers `f64`.

use jackioh_engine::wire::{CATALOG_SETS, CodeFormat, SetName};

// ---- Time units: conversions, not configuration (rows are epoch ms, durations seconds or days) ----

/// Milliseconds in a second (`jackioh-shared`'s).
pub use jackioh_shared::config::MS_PER_SECOND;
/// Nanoseconds in a millisecond, for `time::OffsetDateTime`.
pub const NANOS_PER_MS: i128 = 1_000_000;

// ---- R79: match lifecycle defaults (SPEC §9.5, BUILD §2, whose names these are: never rename them) ----

// The match host's numbers are `jackioh_shared::config`'s: the pure machine decides with them.
pub use jackioh_shared::config::{
    AIM_RELAY_INTERVAL_MS, BOT_WRITE_RETRY_MS, DISCONNECT_GRACE_SECONDS, MATCH_CEILING_MINUTES,
    MATCH_SERVER_ACTION_RETRY_MS, MULLIGAN_CLOCK_SECONDS, PROMPT_CLOCK_SECONDS, REMATCH_OFFER_TTL_MS,
    TURN_CLOCK_SECONDS,
};

// The ladder bots' numbers are `jackioh_shared::config`'s: the bots are a seat of the match host's
// machine (`crates/shared/src/bots/`).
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
/// R79, §9.5: how long an unjoined room stays open, in seconds (fifteen minutes).
pub const ROOM_CODE_TTL_SECONDS: i64 = 15 * 60;
/// R890000, §9.5: how many unclaimed unexpired rooms one host may hold open; `create` refuses a fourth
/// with 409. Three bounds how far one host's rooms amplify a seat race without stranding a host whose old
/// room lingers. Advisory: the seat compare-and-set is what stops a double seat.
pub const MAX_OPEN_ROOMS_PER_HOST: i64 = 3;
/// R3730002: a private lobby's countdown from Start to its board, in seconds. Clients count it from when
/// each sees the Start; the game starts at once, so a restart loses nothing.
pub const LOBBY_START_COUNTDOWN_SECONDS: i64 = 3;

// ---- The code alphabet (§9.4, §9.5) ----

// §9.4: invite codes are 16 characters (80 bits) from a 32-symbol alphabet without 0/O/1/I/l, formatted
// XXXX-XXXX-XXXX-XXXX; §9.5 (R79): room codes are 6 of the same (5 bits a character).
//
// R104: §9.4 does not write the alphabet out; this is the only 32-symbol set matching its exclusions
// (uppercase letters and digits minus 0, O, 1, I). It is uppercase-only, so `l` is excluded by
// upper-casing a typed code before comparison.
pub const CODE_ALPHABET: &str = "23456789ABCDEFGHJKLMNPQRSTUVWXYZ";

/// §9.4: invite codes are 16 characters long (80 bits over `CODE_ALPHABET`).
pub const INVITE_CODE_LENGTH: usize = 16;
/// §9.4: invite codes are formatted in groups of 4, e.g. XXXX-XXXX-XXXX-XXXX.
pub const INVITE_CODE_GROUP_SIZE: usize = 4;
/// §9.4: the separator between groups in the formatted invite code.
pub const INVITE_CODE_SEPARATOR: &str = "-";

// ---- How a typed code is read (R191), and the client's sign-in numbers (R192, R194) ----

// PUBLIC VALUES ONLY. `apps/web` reads this file's generated copy, so everything in it ships to browsers.
// Never add a secret here, or it is in every client bundle: secrets live in the environment
// (`src/env.rs`), which the web never reads.

/// R191: raw code input longer than this is malformed without being read, which bounds a redemption's
/// work. Four times a formatted invite code, room for any spacing a person or mail client adds.
pub const CODE_INPUT_MAX_LENGTH: usize = 64;

/// R191: the shape `jackioh_engine::wire::codes`'s `read_code_input` reads an invite code with.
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
/// R4669000: no separator between the boxes; the stored code is the six digits.
pub const TOTP_CODE_SEPARATOR: &str = "";

/// R4669000: the shape `CodeField` draws a two-step code with (one digit per box, no separator).
pub const TOTP_CODE_FORMAT: CodeFormat = CodeFormat {
    alphabet: TOTP_CODE_ALPHABET,
    length: TOTP_CODE_LENGTH,
    group_size: TOTP_CODE_GROUP_SIZE,
    separator: TOTP_CODE_SEPARATOR,
    max_input_length: CODE_INPUT_MAX_LENGTH,
};

/// R190: how many `X-Forwarded-For` entries, from the right, the deployment's own proxies wrote, when
/// `TRUSTED_PROXY_HOPS` does not say. Zero: with no proxy in front (a local or E2E server) the header is
/// the caller's, and trusting it would let a caller choose its own per-IP bucket. A deployment behind a
/// proxy says so (wrangler.jsonc sets 1).
pub const DEFAULT_TRUSTED_PROXY_HOPS: usize = 0;
/// R190: the most hops `TRUSTED_PROXY_HOPS` may name; anything above it is a misconfiguration.
pub const MAX_TRUSTED_PROXY_HOPS: usize = 5;
/// R190: an IPv6 client is counted by its first this-many bits. Many ISPs delegate a /56 to one home and a
/// tunnel broker routes a /48 to anyone, so a /64 key gave one host 256 (or 65,536) buckets. A /56 closes
/// the home delegation; IPv6 neighbours sharing a /56 share a bucket.
pub const IPV6_RATE_LIMIT_PREFIX_BITS: u32 = 56;

/// The largest request body the API reads, in bytes. Every body is a small JSON object but the account's
/// statistics copy (R1142000), so the cap is `PLAYER_STATS_BYTES_MAX`; past it a body is refused unparsed.
pub const API_MAX_BODY_BYTES: usize = PLAYER_STATS_BYTES_MAX;

/// The client's sign-up check: twelve characters, not Supabase Auth's six, which fall to guessing and
/// credential stuffing. Set the provider's minimum to the same in the Supabase dashboard (Authentication >
/// Providers > Email), or it lets a shorter password through a client that skips this check.
pub const AUTH_PASSWORD_MIN_LENGTH: usize = 12;
/// The auth provider's bcrypt limit, in UTF-8 BYTES (bcrypt reads bytes), not characters.
pub const AUTH_PASSWORD_MAX_LENGTH: usize = 72;
/// R192: the provider's per-address email interval, which the resend button waits out.
pub const AUTH_EMAIL_RESEND_COOLDOWN_SECONDS: i64 = 60;
/// R193: how long this browser remembers the address it signed up or asked a reset with, to match an
/// emailed link against. The provider's links last at most a day, so an older one is someone else's.
pub const AUTH_PENDING_ADDRESS_TTL_SECONDS: i64 = 86_400;
/// R194: a session this close to expiring is renewed before it is used.
pub const AUTH_SESSION_REFRESH_MARGIN_SECONDS: i64 = 60;
/// R194: an open screen's token is renewed ahead of expiry at most once per this many seconds, so a provider
/// issuing tokens shorter-lived than the margin cannot set off a renewal loop.
pub const AUTH_SESSION_RENEWAL_FLOOR_SECONDS: i64 = 10;
/// R194: how long sign-out waits to renew an expired session so it can revoke it, before it loads the
/// landing page anyway. A live session is revoked at once.
pub const AUTH_SIGN_OUT_WAIT_SECONDS: i64 = 5;
/// R194: how long the API remembers that a token's session is live at the auth provider. A session the
/// provider ended (a sign-out, a dropped link session, a password reset) stops being honored within this
/// many seconds, not at its token's expiry.
pub const AUTH_SESSION_LIVE_CACHE_SECONDS: i64 = 30;
/// R159: §9.4 step 1's "verified email" comes from the auth provider; only a yes is remembered, briefly and
/// per user id (`auth.rs`'s `confirmed`, pruned on each insert). An unreachable provider fails closed
/// (unverified). SPEC leaves how brief open: 30 seconds.
pub const EMAIL_CONFIRMED_CACHE_TTL_MS: i64 = 30_000;
/// A request to the auth provider that has not answered in this long is a network failure.
pub const AUTH_PROVIDER_TIMEOUT_SECONDS: i64 = 30;
/// R3209000: how long the API remembers the provider did not answer about one session (R194's check), so
/// an outage costs it one wait per window, not per request. At most `AUTH_SESSION_LIVE_CACHE_SECONDS`
/// (`auth.rs` asserts it). Server-only.
pub const AUTH_SESSION_OUTAGE_CACHE_SECONDS: i64 = 15;
/// R3209000: how long R194's in-request session check (and tier 3's lookup by token, the same call) waits
/// before the provider counts as unreachable; the sign-in grant keeps `AUTH_PROVIDER_TIMEOUT_SECONDS`.
/// Server-only.
pub const AUTH_SESSION_CHECK_TIMEOUT_SECONDS: i64 = 5;
// ---- The sign-in key set (SPEC §9.2, R1144000) ----
// The server verifies Supabase's asymmetric tokens against the project's JWKS, fetched on first use. A
// failed refetch keeps serving the last good set for at most `JWKS_STALE_MAX_MS` past its age, retried at
// most once per `JWKS_COOLDOWN_MS`, so a Supabase blip signs nobody out. A successful fetch replaces the
// set whole, so a dropped key is refused at once. Server-only (`tests/export_config.rs`).

/// R1144000: how long a fetched key set is trusted before it is fetched again (jose's default).
pub const JWKS_CACHE_MAX_AGE_MS: i64 = 10 * 60 * 1000;
/// R1144000: a failed refetch, or a key miss on a recently fetched set, is retried at most this often
/// (jose's `cooldownDuration`), so requests share one fetch instead of queuing fetches.
pub const JWKS_COOLDOWN_MS: i64 = 30_000;
/// R1144000: how long the key-set request may take (jose's `timeoutDuration`).
pub const JWKS_FETCH_TIMEOUT_MS: i64 = 5_000;
/// R1144000: how long past `JWKS_CACHE_MAX_AGE_MS` a failed refetch keeps serving the last good set: about
/// one Supabase access-token lifetime, so no token outlives its own `exp` through the stale set.
pub const JWKS_STALE_MAX_MS: i64 = 3_600_000;
/// A request to this server unanswered this long is a network failure. Longer than the provider's: the
/// first request after the server slept starts its container, which migrates and reseeds first (`release`).
pub const API_REQUEST_TIMEOUT_SECONDS: i64 = 75;
/// How long the gate's "Checking your account…" waits before it offers a way out and says why.
pub const GATE_SLOW_NOTICE_SECONDS: i64 = 5;
/// R192: the code screen rereads `/api/codes/status` when a wait it stated runs out, but never sooner than
/// this after the last read, so a just-lapsed wait cannot make it poll.
pub const CODE_STATUS_RECHECK_FLOOR_SECONDS: i64 = 1;

// ---- The age screen and the terms a player agrees to (SPEC §9.4, R757000, R757001); public ----

/// R757000: the youngest age, in whole years, at which a person may hold an account. The owner's choice:
/// 13 meets COPPA; 16 if EU players are expected (GDPR art. 8: 13 to 16 by member state, default 16). A
/// change asks no existing account again: each age check records the minimum it was checked against.
pub const MIN_ACCOUNT_AGE_YEARS: i32 = 13;
/// R757000: the earliest birth year the age screen offers and the server accepts.
pub const BIRTH_YEAR_EARLIEST: i32 = 1900;
/// R757001: the version of the Terms and Privacy Policy a player agrees to: the terms' "Last updated"
/// date, then the privacy policy's (`TERMS_LAST_UPDATED` in `apps/web/src/routes/terms.tsx`,
/// `PRIVACY_LAST_UPDATED` in `privacy.tsx`, held to it by a web test). A page's change moves its date and
/// so this, and every account agrees again. R970001: a second change on the same day gives its half a
/// letter (`2026-10-15b`, then `c`); `privacy.test.tsx` holds each version to both pages' words.
pub const TERMS_VERSION: &str = "2026-11-05/2026-11-11";

// ---- Redemption rate limits (§9.4) ----

// §9.4 step 2: "reject if this profile made more than 5 attempts in the last hour": `attempts > 5`, never
// `>= 5`. The count is taken before the attempt is logged (`codes.rs` step 2 runs ahead of step 4), so
// attempt N sees N-1 rows and the SEVENTH is the first refused: the spec read literally.
pub const CODE_ATTEMPTS_PER_PROFILE_PER_HOUR: i64 = 5;
// §9.4 step 3: "reject if this IP hash made more than 20": `> 20`, not `>= 20`.
pub const CODE_ATTEMPTS_PER_IP_PER_HOUR: i64 = 20;
/// §9.4: the rolling window both attempt limits above are counted over, in seconds.
pub const CODE_ATTEMPT_WINDOW_SECONDS: i64 = 3600;

// Guessable values (R4008000): codes a caller learns only by being told them. A limit counts guesses
// (distinct codes tried, right or wrong), never requests or frames.

/// R4008000: distinct room, co-op room and lobby codes (right or wrong) one account may try in
/// `CODE_TRY_WINDOW_SECONDS`; once spent, every code lookup of the account is 429 `rate_limited`.
pub const CODE_TRIES_PER_ACCOUNT_PER_HOUR: usize = 10;
/// R4008000: distinct codes one address (R190) may try across all its accounts in the same window.
pub const CODE_TRIES_PER_ADDRESS_PER_HOUR: usize = 60;
/// R4008000: the window both code limits above are counted over, in seconds.
pub const CODE_TRY_WINDOW_SECONDS: i64 = 3600;
/// R4008000: `CODE_TRY_WINDOW_SECONDS` in milliseconds, the unit the limiters count in.
pub const CODE_TRY_WINDOW_MS: i64 = CODE_TRY_WINDOW_SECONDS * 1000;

// ---- Retention: how long the server keeps rows nothing reads any more (no R-row but R1442's) ----
// The privacy policy must state these same periods.

/// Days a `code_attempts` row (profile id, peppered IP hash, time) is kept: far past the
/// `CODE_ATTEMPT_WINDOW_SECONDS` that the limits reading it look back.
pub const CODE_ATTEMPT_RETENTION_DAYS: i64 = 30;
/// Days a finished match's action log is kept after it ended. Only a live match is replayed from its log;
/// the result row, and so the rating history, is kept.
pub const MATCH_ACTION_RETENTION_DAYS: i64 = 90;
/// R1442: days a finished match's play telemetry (`action_timings`, `emote_events`, `match_signals`) is
/// kept after it ended: a year of games for the think-time fits (`jackioh-server timing-fit`).
pub const PLAY_TELEMETRY_RETENTION_DAYS: i64 = 365;
/// R1044001: days a game record's detail (decklists, hands, draws, plays) is kept after it was written.
/// Card figures read the totals it was folded into as written (R1044000), so the detail serves only
/// `stats-export` and the notebooks; its id, source, mode, patch and time stay, so a second write of the
/// same game is still refused.
pub const GAME_RECORD_RAW_RETENTION_DAYS: i64 = 7;
/// How often the retention purge runs; also once at boot, since the container sleeps when idle.
pub const RETENTION_PURGE_INTERVAL_SECONDS: i64 = 3600;
/// R1596000: seconds after a match ended before the retention loop files its missing game record again,
/// so the filing that follows the result has finished and is never raced.
pub const GAME_RECORD_REFILE_GRACE_SECONDS: i64 = 10 * 60;
/// R1596000: seconds after a match ended during which each retention pass refiles its missing game record.
/// Past it, the match gets one try more as the purge is about to take its log.
pub const GAME_RECORD_REFILE_WINDOW_SECONDS: i64 = 24 * 60 * 60;

// ---- The background loops' supervisor (`loops.rs`); no R-row ----

/// How long `loops::spawn_supervised` waits after a loop panics or returns before restarting it. The
/// retention purge and the bot pool tick as they start, so a panic on every tick, or a loop that returns
/// at once, would restart them in a hot loop. Five seconds holds it to one alert line per five seconds.
pub const LOOP_RESTART_DELAY_SECONDS: i64 = 5;
/// How long a sweep step (the matchmaker, the reaper, a sweeper, a retention purge) must have failed on
/// every pass before `loops::FailingStreak` raises `<step>.failing`; `LOOP_FAILING_ALERT_PASSES` must hold
/// too. Five minutes passes over a database blip a reconnect clears, and still reaches the owners before
/// a player gives up on the queue. `ALERT_WINDOW_MS` then holds each event to one notice an hour.
pub const LOOP_FAILING_ALERT_MS: i64 = 5 * 60 * 1000;
/// How many passes in a row a sweep step must fail before `<step>.failing`, beside
/// `LOOP_FAILING_ALERT_MS`: three keeps one unlucky pass of a slow loop (the hourly purge) from a streak.
pub const LOOP_FAILING_ALERT_PASSES: u32 = 3;
/// How many internal errors in a row, with no other answer between, one route (or socket upgrade) must
/// give before `http::RouteHealth` raises `api.route.failing`; `ROUTE_FAILING_ALERT_MS` must hold too. Five
/// in a row is no unlucky request but a broken route (a bad migration, say).
pub const ROUTE_FAILING_ALERT_COUNT: u32 = 5;
/// How long a route's run of internal errors must last before `api.route.failing`, beside
/// `ROUTE_FAILING_ALERT_COUNT`. A minute passes over a database blip, and is quicker than the loops'
/// `LOOP_FAILING_ALERT_MS` because a player waits on the route. `ALERT_WINDOW_MS` then holds it to one
/// notice an hour.
pub const ROUTE_FAILING_ALERT_MS: i64 = 60 * 1000;

// ---- The probes and the shutdown (`api/health.rs`, `app::serve_until`); no R-row ----

/// How long `GET /readyz` waits for the store to answer `select 1` before it answers 503. The pool retries
/// a refused connection until its 10 s checkout timeout (`POOL_ACQUIRE_TIMEOUT_MS`), so without this a
/// dead database would hold the probe instead of failing it.
pub const READINESS_PROBE_TIMEOUT_MS: i64 = 2_000;
/// How long `app::serve_until`'s drain may run after SIGTERM or Ctrl-C before it stops waiting and still
/// exits 0. Under the 30 s between SIGTERM and the kill that the Worker gives a container on an older image
/// (apps/edge's `RETIRE_WAIT_MS`) and `docker stop -t 30` in `tests/deploy/rehearse.sh` gives.
pub const SHUTDOWN_DRAIN_SECONDS: i64 = 20;
/// How often the drain checks whether every match socket has finished.
pub const SHUTDOWN_SOCKETS_POLL_MS: i64 = 50;

// ---- The Postgres pool (`db/pg.rs`); no R-row ----

/// A pooled connection idle this long is pinged before a request gets it (`pg::pool_options`'s
/// `before_acquire`), saving most requests a round trip. Half `POOL_IDLE_TIMEOUT_MS` (10 s), which sits
/// under Supavisor's cut.
pub const POOL_PING_AFTER_IDLE_MS: i64 = 5_000;
/// The connections the pool keeps warm while the server is quiet, so a request after a quiet minute pays
/// no TCP, TLS and Postgres login. The pool still connects lazily: it keeps up to this many of those
/// requests opened, and refills to it when a burst's are retired. A u32, as sqlx takes it.
pub const POOL_MIN_CONNECTIONS: u32 = 2;
/// How often `pg::heartbeat` pings the warm connections: under `POOL_PING_AFTER_IDLE_MS`, so none is
/// pinged at checkout, and so under the idle timeout, which never retires one.
pub const POOL_HEARTBEAT_MS: i64 = 4_000;

// ---- Online replays (R768); a page of steps is the engine's `REPLAY_PAGE_STEPS` ----
// PUBLIC: the client reads the list's page and the routes' allowance.

/// How many finished matches one page of `GET /api/replays` lists, newest first.
pub const REPLAY_LIST_PAGE: usize = 10;
/// How many opened replays (each its folded log's checkpoints, R768) the server keeps in memory; opening
/// another drops the one used longest ago.
pub const REPLAY_CACHE_MATCHES: usize = 16;
/// How long an opened replay stays in memory after it was opened, in seconds.
pub const REPLAY_CACHE_TTL_SECONDS: i64 = 600;
/// Requests per minute per account to the two replay routes together, on top of R109's API-wide
/// allowance: opening a replay folds a whole game.
pub const REPLAY_REQUESTS_PER_MINUTE: usize = 60;
/// SPEC §9.8, R3500000: how many replay folds run at once, 1v1 and co-op together. An opening not kept in
/// memory folds its whole game off the runtime (R768), on a quarter of a processor (`wrangler.jsonc`) where
/// a 256-action game takes about 200 ms of a core (`jackioh perf`). One keeps the blocking pool free for
/// the live matches' folds, as `PRACTICE_VERIFY_CONCURRENCY` does for practice's.
pub const REPLAY_FOLDS_RUNNING_MAX: usize = 1;
/// SPEC §9.8, R3500000: how long, in ms, an opening not kept in memory waits for the same match's running
/// fold and for its turn among `REPLAY_FOLDS_RUNNING_MAX` before a 429 (`REPLAY_FOLD_RETRY_AFTER_MS`). Well
/// under `API_REQUEST_TIMEOUT_SECONDS`; the fold itself is not timed.
pub const REPLAY_FOLD_WAIT_MS: u64 = 5_000;
/// SPEC §9.8, R3500000: the wait a refusal past `REPLAY_FOLD_WAIT_MS` states (`retryAfterMs`, R192): about
/// what a long game's fold takes to leave room.
pub const REPLAY_FOLD_RETRY_AFTER_MS: i64 = 2_000;

// ---- Constant-time failure (§9.4, BUILD M6-T1) ----

// §9.4: "Missing, expired and exhausted codes return an identical error in identical time." Every
// redemption response, success or failure, is padded to at least this long, so its time never leaks which
// check failed; BUILD M6-T1 wants the three failures within 5 ms of each other over 50 samples.
//
// R107: §9.4 does not fix the floor. 250 ms is above a slow round trip to Postgres (steps 1-5 of the §9.4
// transaction plus a few hash comparisons) and still unnoticeable to a human clicking "redeem".
pub const REDEMPTION_RESPONSE_FLOOR_MS: i64 = 250;

// §9.4: the one client-facing message for missing, expired and exhausted codes: never tell the three
// apart in text or timing.
pub const REDEMPTION_IDENTICAL_ERROR: &str = "This invite code is invalid.";

// ---- The operator's redemption pause (§9.4) ----

// R4131000 (replacing R106's breaker): no count of failures pauses redemption for everyone. §9.4 steps 2
// and 3 block one profile and one address for their hour; the database's switch (`moderate redemption
// off`) is the only pause.
/// R4131000: seconds this process keeps refusing redemption before the store after the database answered
/// that it is paused, so the code screen says "paused" and further presses spend no try. The switch is
/// re-read once it lapses.
pub const REDEMPTION_PAUSE_MIRROR_SECONDS: i64 = 600;

// ---- The invite-cluster watch (§9.8) ----

// §9.8 (abuse surface): "Multi-accounting to farm rating: invite codes; watch for clusters of accounts
// sharing an IP hash." `jackioh-server invite-clusters` is that watch: an offline report a person reads,
// never a ban, as many people can share an address (a campus, a household, a carrier's NAT). SPEC fixes
// no threshold or window, so these are advisory defaults the command's flags override, read by no client.

/// §9.8: how far back the watch counts attempts by default, in seconds. A week: farming rating takes
/// accounts made over days, which the rate limit's hour would never see. `code_attempts` rows are kept
/// `CODE_ATTEMPT_RETENTION_DAYS`, which bounds the window.
pub const INVITE_CLUSTER_WINDOW_SECONDS: i64 = 7 * 24 * 3600;
/// §9.8: how many distinct accounts one IP hash must be behind, by default, for the watch to list it. A
/// household or dorm room stays under it; a farm worth the trouble does not.
pub const INVITE_CLUSTER_MIN_ACCOUNTS: i64 = 6;
/// §9.8: how many characters of an IP hash the report prints: enough to tell two apart and find one in the
/// table, too few to stand in for the hash.
pub const INVITE_CLUSTER_HASH_PREFIX_LEN: usize = 8;

// ---- Matchmaking (§9.5, BUILD M7-T3) ----

/// §9.5: the rating window's starting half-width, in rating points, when a ticket enqueues.
pub const RATING_WINDOW_START: i64 = 100;
/// §9.5: the rating window widens by this many rating points every `RATING_WINDOW_WIDEN_EVERY_SECONDS`.
pub const RATING_WINDOW_WIDEN_BY: i64 = 50;
/// §9.5: the cadence, in seconds, of the rating window's widening.
pub const RATING_WINDOW_WIDEN_EVERY_SECONDS: i64 = 10;
/// R640001: the seconds a ticket waits before its window reaches `MAX_FAIR_GAP`, exactly at a widening
/// (the gap is a whole number of widenings past `RATING_WINDOW_START`). PUBLIC: e2e spec 19 reads it.
pub const RATING_WINDOW_FULL_AFTER_SECONDS: i64 =
    (MAX_FAIR_GAP - RATING_WINDOW_START) / RATING_WINDOW_WIDEN_BY * RATING_WINDOW_WIDEN_EVERY_SECONDS;

// §9.5: "Pairing runs on enqueue plus a sweeper every few seconds"; R108 fixes 3 s, so a ticket is rarely
// left past its next widening before it is reconsidered, without hammering the ticket table.
pub const MATCHMAKER_SWEEP_INTERVAL_SECONDS: i64 = 3;

/// R897000: how long, in ms, a queued ticket may go unheard from before the pairing sweep cancels it. Six
/// missed `SERIES_POLL_SECONDS` polls, so a flaky connection keeps a real player, and under
/// `BOT_FALLBACK_MIN_SECONDS`, so expiry runs before the empty-queue fallback could seat the absent player.
pub const QUEUE_TICKET_STALE_MS: i64 = 12_000;
/// R897000: how many `GET /api/auth/me` reads in a row must say the ticket is gone before the client stops
/// waiting with a rejoin message. Two, so one failed or slow read cannot end a live queue.
pub const QUEUE_ENDED_AFTER_READS: usize = 2;
/// R4446000: seconds a cancelled queue ticket is kept, from its enqueue, before the hourly purge may delete
/// it. The enqueue's read-back and the pairing's re-read both happen within one request, long before.
pub const QUEUE_TICKET_CANCELLED_KEEP_SECONDS: i64 = 3600;

/// R640002: the window the queue readout counts over, in seconds: the waits of the tickets claimed in it
/// and the games that ended in it.
pub const QUEUE_READOUT_WINDOW_SECONDS: i64 = 3600;
/// R640002: the quantile of a mode's counted waits the expected wait is: the upper quartile, so "usually
/// under" holds for three waits in four.
pub const QUEUE_WAIT_QUANTILE: f64 = 0.75;
/// R640002: the fewest counted waits a mode needs before the readout states an expected wait.
pub const QUEUE_WAIT_MIN_SAMPLES: usize = 5;
/// R640002: the expected wait is rounded up to the next multiple of this many seconds.
pub const QUEUE_WAIT_STEP_SECONDS: i64 = 10;
/// R1996000: how long, in seconds, the server keeps the queue readout it counted, so every waiting
/// client's polls share one count. Short beside `QUEUE_READOUT_WINDOW_SECONDS`, so it is never visibly late.
pub const QUEUE_READOUT_CACHE_TTL_SECONDS: i64 = 5;
/// R3207000: how often, in seconds, the lobby's wait re-reads the queue readout after its first read.
/// Beyond `QUEUE_READOUT_CACHE_TTL_SECONDS`, so every read counts anew, and well inside
/// `QUEUE_READOUT_WINDOW_SECONDS`. The wait's `GET /api/auth/me` read keeps `SERIES_POLL_SECONDS`: it
/// keeps the ticket alive (R897000), the readout does not.
pub const QUEUE_POPULATION_POLL_SECONDS: i64 = 30;

/// §9.5: the half-width of the acceptable rating gap for a ticket that has waited `waited_seconds`, shared
/// by the pairing query and its tests. `RATING_WINDOW_START` at 0, it widens by `RATING_WINDOW_WIDEN_BY`
/// every `RATING_WINDOW_WIDEN_EVERY_SECONDS` and stops at `MAX_FAIR_GAP` (R640001), reached at
/// `RATING_WINDOW_FULL_AFTER_SECONDS`.
pub fn rating_window(waited_seconds: f64) -> f64 {
    let clamped_wait = waited_seconds.max(0.0);
    let widen_steps = (clamped_wait / RATING_WINDOW_WIDEN_EVERY_SECONDS as f64).floor();
    (RATING_WINDOW_START as f64 + widen_steps * RATING_WINDOW_WIDEN_BY as f64).min(MAX_FAIR_GAP as f64)
}

// ---- The hidden rating: Glicko-2 (SPEC §9.12, R603), `jackioh-shared`'s `src/ranked/glicko2.rs` ----

/// The hidden rating's numbers, `jackioh-shared`'s.
pub use jackioh_shared::config::{
    GLICKO_CONVERGENCE, GLICKO_MAX_ITERATIONS, GLICKO_SCALE, GLICKO_TAU, RATING_DEVIATION_START,
    RATING_START, RATING_VOLATILITY_START,
};

// ---- The visible ladder (SPEC §9.12, R605–R608), `jackioh-shared`'s `src/ranked/ladder.rs` ----
// PUBLIC: the client reads the shape (divisions, pips, placements) to draw a rank it is handed.

/// The visible ladder's numbers, `jackioh-shared`'s.
pub use jackioh_shared::config::{
    JLORIOUS_SIZE, RANK_CONVERGENCE_GAP_PIPS, RANK_CONVERGENCE_PIPS, RANK_DIVISIONS_PER_TIER, RANK_LOSS_PIPS,
    RANK_PIPS_PER_DIVISION, RANK_PLACEMENT_GAMES, RANK_STREAK_BONUS_PIPS, RANK_STREAK_LENGTH,
    RANK_TIER_PERCENTS, RANK_WIN_PIPS, RankTierPercents,
};

/// R2101000: the ranked win streak (R606's `streak`) from which the profile and a ranked match's line show
/// a flame with its count; only the client reads it. Three, where R606's bonus starts, but apart from
/// `RANK_STREAK_LENGTH` so each tunes alone.
pub const RANK_STREAK_FLAME_LENGTH: i32 = 3;

// ---- Usernames (SPEC §9.4, R1432–R1435); the checks are `src/username/` ----

/// R1432: the fewest user-perceived characters (extended grapheme clusters) a base name may have: two, so
/// two-character Chinese, Japanese and Korean names fit. The `#n` tag never counts.
pub const USERNAME_MIN_LENGTH: usize = 2;
/// R1432: the most user-perceived characters a base name may have.
pub const USERNAME_MAX_LENGTH: usize = 16;
/// R1432: the most combining marks in a row after a letter, enough for the scripts that write
/// vowels and tones as marks (Devanagari, Thai) and too few for stacked "Zalgo" text.
pub const USERNAME_MAX_MARKS: usize = 3;
/// R1432: raw input longer than this many code points is refused as too long unnormalized, so a huge query
/// costs nothing to refuse. Far above `USERNAME_MAX_LENGTH`: one user-perceived character can hold many
/// code points (a letter with its marks, an Indic conjunct: `स्त्री` is six), so sixteen can pass 64.
pub const USERNAME_INPUT_MAX_CHARS: usize = 256;
/// R1435: how long after a change of username the next one is allowed (24 hours).
pub const USERNAME_CHANGE_COOLDOWN_SECONDS: i64 = 86_400;
/// R1435: how long the client waits after the last keystroke before it asks for a preview.
pub const USERNAME_PREVIEW_DEBOUNCE_MS: i64 = 400;
/// R1434: the base name of every new account's default, `Player#n`, always tagged.
pub const USERNAME_DEFAULT_BASE: &str = "Player";

// ---- Username sign-in (SPEC §9.4, R1443); the route is `src/api/auth.rs`'s `username_sign_in` ----

/// R1443: how many username sign-ins one address may try in a window, and, counted apart, how many
/// may be tried at one username.
pub const USERNAME_SIGN_IN_ATTEMPTS_PER_WINDOW: usize = 10;
/// R1443: the window `USERNAME_SIGN_IN_ATTEMPTS_PER_WINDOW` counts in (5 minutes).
pub const USERNAME_SIGN_IN_WINDOW_SECONDS: i64 = 300;

// ---- Seasons (SPEC §9.12, R609); the reset is `jackioh-shared`'s `src/ranked/season.rs` ----

/// The season reset's numbers, `jackioh-shared`'s.
pub use jackioh_shared::config::{SEASON_RESET_DEVIATION_BOOST, SEASON_RESET_STRENGTH};
// ---- Action flooding (§9.8) ----

// §9.8: "Per-match rate limit in the actor, per-account rate limit at the API"; SPEC fixes neither number.
// R109: 5 actions a second sustained per match covers legitimate play (a fast combo turn is a handful of
// actions) and blocks a scripted flood.
pub const MATCH_ACTIONS_PER_SECOND: usize = 5;
// R109: 300 requests a minute per account across the API is generous for polling and UI use, and bounds a
// runaway or malicious client.
pub const API_REQUESTS_PER_MINUTE: usize = 300;
/// R835000: how many refused actions from one seat, inside `REJECTION_ALERT_WINDOW_MS`, raise
/// `match.rejections.unusual` (§9.8). Twenty: a lost player mashing End turn out of turn stays under it, a
/// scripted flooder crosses it in seconds. Counted strictly over, so exactly this many stay silent.
pub const REJECTION_ALERT_THRESHOLD: usize = 20;
/// R835000, R835002: the rolling window, in ms, of the rejection and malformed-frame counts. A minute: abuse
/// in a live match (§9.8) is bursty, and this wide a window keeps a rapid test's sends inside one.
pub const REJECTION_ALERT_WINDOW_MS: i64 = 60_000;
/// R1717000: how many requests the API's rate limit (`API_REQUESTS_PER_MINUTE`) refuses one account or
/// address, inside `API_REJECTION_ALERT_WINDOW_MS`, before `api.rejections.unusual` (§9.8). Twenty, as a
/// seat's: a client that waits out `retryAfterMs` (R192) is refused about once per wait, a script that
/// ignores it crosses twenty in a second. Counted strictly over, so exactly this many stay silent.
pub const API_REJECTION_ALERT_THRESHOLD: usize = 20;
/// R1717000: the rolling window, in ms, `API_REJECTION_ALERT_THRESHOLD` counts in, and the least time
/// between two alerts for one key: the API limit's own minute, so a sustained flood alerts once a minute.
pub const API_REJECTION_ALERT_WINDOW_MS: i64 = 60_000;
/// R2478000: how many verified auth users' profile ids the router remembers (`api::http::KnownProfiles`),
/// so a request from an account whose `API_REQUESTS_PER_MINUTE` is spent is refused before the store is
/// read. Ten thousand fits far more accounts than a minute brings in about two megabytes; past it the user
/// remembered longest ago is dropped and reads the store again.
pub const KNOWN_PROFILES_MAX: usize = 10_000;
/// R835002: how many malformed frames from one seat, inside `REJECTION_ALERT_WINDOW_MS`, the actor answers
/// before it closes that seat's socket. A stale client sends a few, never ten, so past it is a flooder.
pub const MALFORMED_FRAMES_PER_WINDOW: usize = 10;
/// R2609000: the least time between two later hellos of one watcher's socket that the actor answers
/// (R1103000); a sooner one is dropped unanswered. R2686000 holds a player's socket to it too, on
/// `/ws/match` and `/ws/duos`, per socket generation; a new generation's first hello (a reattach) is always
/// answered. A second: a page probes only after its socket was quiet past `WS_PING_INTERVAL_SECONDS` and
/// any answer ends the quiet (R1441), so a real probe never falls inside it, while a scripted flood costs a
/// view a second. R3214000 holds a `/ws/social` socket's hellos to it: one social read a second at most.
pub const WATCH_HELLO_INTERVAL_MS: i64 = 1_000;
/// Match sockets one client address may hold at once, handshakes in progress included; no R-row. A player
/// needs one per match, plus one while it reconnects; ten leaves room for several players behind one home
/// or campus. Past it the upgrade is refused with 429 before the handshake is read. `/ws/social`'s sockets
/// count apart, against a cap of the same size, so idle tabs never take a match socket's room (R3214000).
pub const WS_MAX_CONNECTIONS_PER_ADDRESS: usize = 10;
/// R1441: how often the server pings an attached match socket: well under the 60-second idle limit common
/// proxies hold a quiet connection to, so the ping keeps the path open. Only attached sockets are pinged,
/// so an idle server still sleeps.
pub const WS_PING_INTERVAL_SECONDS: i64 = 15;
/// R1441: how long a match socket may send no frame (a pong counts) before the server drops it, which is a
/// disconnect and starts the seat's grace (§9.5, R79). Three ping intervals, so a slow mobile link that
/// loses a pong or two stays.
pub const WS_IDLE_TIMEOUT_SECONDS: i64 = 45;
/// R1441, §9.8: how many frames a match socket's outgoing queue holds before the socket is closed for not
/// reading. Views are full snapshots, so a reconnect loses nothing; a reader that keeps up holds a few.
pub const WS_OUTBOX_MAX_FRAMES: usize = 256;

// ---- The reaper (§9.5) ----

// §9.5: "a reaper resolves anything past the ceiling"; R108 fixes its cadence at 30 s. The ceiling is a
// 60-minute wall clock, so this resolves a stuck match promptly without scanning `matches` too often.
pub const MATCH_REAPER_INTERVAL_SECONDS: i64 = 30;
/// R1450: how long past its `ceiling_at` an `open` matches row stays before the reaper deletes it
/// (`api::results::reap_open_matches`). A room's `ceiling_at` is its expiry and a queue reservation's its
/// claim, so this is the time a start may still take after either. Five minutes outlasts a Conquest
/// series' first game, started or given up within `SERIES_PICK_SECONDS + SERIES_START_GIVE_UP_SECONDS`.
pub const OPEN_MATCH_REAP_GRACE_SECONDS: i64 = 5 * 60;
/// §9.5's "every ending records a result", under two first writers at once (a live actor and the reaper on
/// the same match). Neither's `getByMatch` sees the other's uncommitted write, so the loser learns of the
/// race when its insert hits `results_pkey` and reruns the whole write, which returns the winner's row or,
/// if the winner rolled back, lands this one. Three losses in a row is a storm, not a race (the bound R263
/// gives a series transition's compare-and-set).
pub const RESULT_WRITE_ATTEMPTS: usize = 3;
/// R1437: how many times the match actor tries to write a finished game's result
/// (`api::results::record_result`) before it lets go of the match. Each try is the whole transaction, so a
/// failed one leaves the match `live` with both players in it. Three tries outlast a blip in the store; the
/// rebuild R1437 falls back on outlasts an outage.
pub const MATCH_RECORD_RESULT_ATTEMPTS: usize = 3;
/// R1437: the wait before the match actor's second try at a result, doubled before each later one (250 ms,
/// then 500 ms).
pub const MATCH_RECORD_RESULT_BACKOFF_MS: i64 = 250;
/// The fewest logged actions a match must hold for the restart drain to checkpoint it
/// (`actor::checkpoint`): a shorter log is cheap to fold whole (about 0.39 ms an action, the telemetry's
/// replay 0.50 ms, against some 0.3 ms to serialize and hash a 75 KB checkpoint, plus its write). A co-op
/// or 2v2 match's too (`duos::checkpoint`), whose actor also stores one after every row whose seq is a
/// multiple of it, so a crash costs at most this many rows' fold.
pub const MATCH_CHECKPOINT_MIN_ACTIONS: i64 = 32;
/// The shape of a checkpoint's body and of what the server folds a log to; a checkpoint stamped with
/// another is refused and the whole log folded. Bump it when a server change alters the body
/// (`actor::checkpoint::CheckpointBody`, `duos::checkpoint::DuosCheckpointBody`), the setup a rebuild folds
/// with (`Registry::rebuild`'s arguments, `DuosRegistry::rebuild`'s fold inputs) or the bot turns it reads
/// (`bot_moved_turns`). A change to the engine, the cards, `actor/engine.rs`, `actor/telemetry.rs` or
/// `duos/engine.rs` needs none: the rules fingerprint (`build.rs`) refuses those.
pub const MATCH_CHECKPOINT_VERSION: i32 = 1;

// ---- Bug reports (`bug_reports.rs`): a match its own log does not reproduce; operational, no R-row ----

/// The repository a report is filed in when `CREATE_ISSUES_TOKEN` is set and `GITHUB_ISSUES_REPO` is not.
pub const BUG_REPORT_REPO_DEFAULT: &str = "Jlore-Studios/JackiOh";
/// GitHub's REST API, which a report is filed through.
pub const BUG_REPORT_API_URL: &str = "https://api.github.com";
/// The labels a report carries: a micro patch's type, the night bot's queue (bot/README.md), the strong
/// tier (CLAUDE.md rule 11: the server is hard) and the front of the queue, as a match that does not
/// rebuild is a broken game.
pub const BUG_REPORT_LABELS: &[&str] = &["patch", "bot:build", "difficulty:hard", "priority:high"];
/// How many issues one process opens in `BUG_REPORT_WINDOW_MS`, one per failure signature
/// (`bug_reports::Signature`). A determinism break shows on every match a deploy rebuilds, which share a
/// signature and so an issue; a signature past this is only logged.
pub const BUG_REPORTS_PER_WINDOW: usize = 5;
/// The window `BUG_REPORTS_PER_WINDOW` counts in.
pub const BUG_REPORT_WINDOW_MS: i64 = 60 * 60 * 1000;
/// How long one request to GitHub may take before the report is given up (logged either way).
pub const BUG_REPORT_TIMEOUT_MS: u64 = 10_000;
/// How many refused actions a report lists one by one; the rest are counted.
pub const BUG_REPORT_LISTED_ACTIONS: usize = 10;
/// How many matches one signature's issue lists. Each edits the issue's body, so this bounds the edits as
/// `BUG_REPORTS_PER_WINDOW` bounds the issues; a later match is only logged (`bug.found`).
pub const BUG_REPORT_LISTED_MATCHES: usize = 20;

// ---- Alerts (`alerts.rs`): an alert told to people, as a GitHub issue and an email; no R-row ----

/// An event makes at most one notice in this long per process. The rest are counted, and the next notice
/// says how many.
pub const ALERT_WINDOW_MS: i64 = 60 * 60 * 1000;
/// How many alerts wait for the notifier's task before a new one is dropped (its log line stays).
pub const ALERT_QUEUE: usize = 64;
/// The labels an alert's issue carries: the repository's type and `human`, which triage assigns to both
/// and which keeps the bots off it.
pub const ALERT_ISSUE_LABELS: &[&str] = &["architecture", "human"];
/// Events whose own issue is filed elsewhere, which an alert's issue would repeat (`bug.found`,
/// `bug_reports.rs`). They are still emailed.
pub const ALERTS_FILED_ELSEWHERE: &[&str] = &["bug.found"];
/// Resend's API, which an alert's email is sent through.
pub const ALERT_EMAIL_API_URL: &str = "https://api.resend.com/emails";
/// Who an alert's email is from: an address on the domain Resend sends jackioh.com's mail for
/// (infra/cloudflare.tf), as the sign-in mail is.
pub const ALERT_EMAIL_FROM: &str = "JackiOh alerts <no-reply@jackioh.com>";
/// How many alert emails one process sends in `ALERT_EMAIL_DAY_MS`: well under Resend's free plan's 100 a
/// day, which the sign-in mail shares.
pub const ALERT_EMAILS_PER_DAY: usize = 10;
/// The day `ALERT_EMAILS_PER_DAY` counts in.
pub const ALERT_EMAIL_DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// How long the request to Resend may take before the email is given up (logged); GitHub's take
/// `BUG_REPORT_TIMEOUT_MS`.
pub const ALERT_TIMEOUT_MS: u64 = 10_000;

// ---- Client errors: a crash in a player's browser, told to the owners as the `client.error` alert ----

/// The longest error message a client report keeps; the rest is cut. The web reads it too.
pub const CLIENT_ERROR_MESSAGE_MAX_CHARS: usize = 300;
/// The longest stack a client report keeps; the rest is cut. The web reads it too.
pub const CLIENT_ERROR_STACK_MAX_CHARS: usize = 2000;
/// The longest route or catalog version a client report keeps.
pub const CLIENT_ERROR_FIELD_MAX_CHARS: usize = 64;
/// The largest client report body, in bytes, refused before it is counted.
pub const CLIENT_ERROR_BODY_MAX_BYTES: usize = 8192;
/// How many client reports one address may send in `CLIENT_ERROR_WINDOW_MS`.
pub const CLIENT_ERROR_REPORTS_PER_ADDRESS: usize = 10;
/// How many client reports one account may send in `CLIENT_ERROR_WINDOW_MS`, from any address.
pub const CLIENT_ERROR_REPORTS_PER_ACCOUNT: usize = 10;
/// The window of both client-report limits.
pub const CLIENT_ERROR_WINDOW_MS: i64 = 10 * 60 * 1000;
/// What raised a client report: an error the route boundary caught, an uncaught `error` event or an
/// `unhandledrejection`.
pub const CLIENT_ERROR_TRIGGERS: &[&str] = &["boundary", "error", "unhandledrejection"];

// ---- Glitch (SPEC §7, R678, R679) ----

/// R678: how many other players' last server boards a match samples as it is created, one per seat, for a
/// Glitch's boards outcome; fewer when fewer other players have one.
pub const GLITCH_BOARDS_SAMPLED: usize = 2;
/// R679: the WebSocket close code a voided match's sockets get, beside `MATCH_VOIDED_CLOSE_REASON`
/// (`actor/protocol.rs`). In the 4000–4999 application range, read as HTTP's 410 Gone. The clients' last
/// `view` already shows the game over with reason `voided`.
pub const MATCH_VOIDED_CLOSE_CODE: u16 = 4410;
/// R3694000: what the reaper closes a finished match's still-open sockets with (seats' and watchers', 1v1
/// and co-op) once `REMATCH_OFFER_TTL_MS` has passed since its end, beside "the match is over". Final: no
/// client reconnects on it.
pub const MATCH_OVER_CLOSE_CODE: u16 = 4411;
/// R3767000: the close code a seat's replaced socket gets when a newer socket of the same account takes
/// the seat (a second tab or device), 1v1 and co-op, beside `SEAT_TAKEN_CLOSE_REASON`. No client reconnects
/// on it, so two clients of one account stop taking the seat from each other; an older client reads it as
/// a drop and reconnects. A watcher's replacement stays 1000.
pub const SEAT_TAKEN_CLOSE_CODE: u16 = 4412;
/// R3767000: the reason that close carries.
pub const SEAT_TAKEN_CLOSE_REASON: &str = "this game is open somewhere else";

// ---- Saved decks and trios (SPEC §9.4, R250–R256); PUBLIC: the deck builder imports these too ----

/// R250: how many named decks a profile may save. Mirrored in `app.settings` (0007).
pub const MAX_SAVED_DECKS: usize = 10;
/// R252: how many trios a profile may save. Mirrored in `app.settings` (0007).
pub const MAX_SAVED_TRIOS: usize = 5;
/// R250, R252: the longest deck or trio name, in characters once trimmed: room for "Midrange Humans
/// (anti-aggro)", short enough for a tab, a list row and a message. Mirrored in `app.settings` (0007).
pub const DECK_NAME_MAX_LENGTH: usize = 40;
/// §9.4, R3212001: the most items, saves and deletions together, one `POST /api/decks/sync` carries:
/// every deck and trio a profile can hold, saved and deleted, so one autosave pass fits. A longer list is
/// 400, running none of it.
pub const DECK_SYNC_ITEMS_MAX: usize = 2 * (MAX_SAVED_DECKS + MAX_SAVED_TRIOS);
/// R250: the most draft issues one refused save lists in its `details`. A real deck of `DECK_SIZE` cards
/// breaks D1–D4 about fifty times; junk ids could break D3 thousands of times and turn a 64 KiB request
/// into a far larger answer. The first issue is still the error's message, so nothing fixable is hidden.
pub const DRAFT_ISSUES_REPORTED_MAX: usize = 50;
/// R255: the deck-code format's version. Version 2 (docs/classic-sets.md B2.2) writes each card's set with
/// its number (`catalog_number_set_offset`); a code of any version but this or
/// `DECK_CODE_CORE_ONLY_VERSION` is refused. A later set takes an offset of its own and leaves the version
/// alone (R1410), so every code minted before still reads.
pub const DECK_CODE_VERSION: i32 = 2;
/// R255: the one older deck-code version still read: every code minted before v0.2.0, numbered in Core.
pub const DECK_CODE_CORE_ONLY_VERSION: i32 = 1;

/// R255, R339 (B2.2), R1410: a card's catalog number in a version 2 deck or trio code is its §5 index plus
/// its set's offset, a stride per place in the catalog order (Core n, Classic 1000 + n, Classic+ 2000 + n,
/// Meditative 3000 + n, Meditative+ 4000 + n, Stinkyscape 5000 + n, Training Grounds 6000 + n), written as
/// LEB128. No set holds 1000 cards, so a number names one set and one card.
pub const CATALOG_NUMBER_SET_STRIDE: i32 = 1000;

/// R255, R339, R1410, R3114000: a set's offset in a version 2 deck or trio code, its place in the catalog
/// order (`CATALOG_SETS`, the set table's) times `CATALOG_NUMBER_SET_STRIDE`, or `None` for a set the
/// catalog does not order (Boss, Boss-X). Each later set took the next thousand (R1420, R1178000,
/// R1857000); a set's row is appended to the table and never moved, so a code minted before a set shipped
/// reads as it did. The client reads the shipped offsets (`CATALOG_NUMBER_SET_OFFSETS`, `serverConfig.ts`).
pub fn catalog_number_set_offset(set: SetName) -> Option<i32> {
    let place = CATALOG_SETS.iter().position(|listed| *listed == set)?;
    i32::try_from(place)
        .ok()
        .map(|place| place * CATALOG_NUMBER_SET_STRIDE)
}
/// R255: raw deck-code input longer than this is refused unread. A v1 code for a full deck with the
/// longest name is under 200 characters; the rest is room for what a chat client wraps around a paste.
pub const DECK_CODE_MAX_INPUT_LENGTH: usize = 512;
/// R256: how long the builder waits after the last edit before it saves.
pub const DECK_AUTOSAVE_DEBOUNCE_MS: i64 = 800;
/// R256: how long the builder waits before it tries a failed save again.
pub const DECK_AUTOSAVE_RETRY_SECONDS: i64 = 5;
/// R2100000: how many earlier versions the account keeps of one deck; a save past it drops the oldest.
/// Twenty covers an evening's tinkering and keeps a deck's history to a few kilobytes.
pub const DECK_VERSIONS_KEPT: usize = 20;
/// R2100000: a save this soon after the deck's newest version replaces it rather than keeping another, so
/// a burst of edits (saved `DECK_AUTOSAVE_DEBOUNCE_MS` after each pause) is one version. The window runs
/// from the newest version's own save, which each replacing save moves on.
pub const DECK_VERSION_DEBOUNCE_MS: i64 = 60_000;
/// R339: the trio-code format's version. Version 2 writes each deck as a version 2 deck code does; a code
/// of any version but this or `TRIO_CODE_CORE_ONLY_VERSION` is refused.
pub const TRIO_CODE_VERSION: i32 = 2;
/// R339: the one older trio-code version still read, whose decks carry Core numbers.
pub const TRIO_CODE_CORE_ONLY_VERSION: i32 = 1;
/// R339: raw trio-code input longer than this is refused unread. A trio code is about 200 characters for
/// ASCII names and under 1,100 at worst (four-byte characters filling every name); the rest is room for
/// what a chat client wraps around a paste.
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
/// abandoned (unrated). A game unstarted this long cannot start (its frozen decks no longer build, say,
/// after a catalog change), and without an end both players would be held out of the queue. Eight sweeps
/// past the start grace.
pub const SERIES_START_GIVE_UP_SECONDS: i64 = 120;
/// R263: how many times one request re-reads a series and re-applies its transition after losing the
/// compare-and-set, before a 409. Each loss is another writer's transition landing, and a series has a
/// handful of writers, so three losses in a row is a storm, not a race worth waiting out.
pub const SERIES_WRITE_ATTEMPTS: usize = 3;
/// How often the series screen and the match screen's series banner re-read the series; the banner (and
/// the rematch buttons, R3207002) only while no open match socket pushes it (R3213000).
pub const SERIES_POLL_SECONDS: i64 = 2;
/// R3213000: the version of the match socket's post-game frames (`jackioh_shared::host::post_game`). A
/// client reads only the one it knows and polls otherwise, so a changed shape takes the next number.
pub const POST_GAME_FRAME_VERSION: u32 = 1;
/// R3207001: how often, in seconds, the live-game banner (the landing and practice pages') re-reads the
/// account for the game it names: a missed tick only shows it a few seconds late. The queue follow keeps
/// `SERIES_POLL_SECONDS` for the ticket's sake (R897000).
pub const LIVE_GAME_POLL_SECONDS: i64 = 10;
/// How long the lobby shows "Match found! Taking you to your game…" before navigating, so the pairing
/// reads as an arrival, not a vanish. A `setStatus` then a synchronous `navigate` never paints: the lobby
/// unmounts in the same render (`main.tsx` keys the gate and the error boundary by path).
pub const MATCH_FOUND_NAV_DELAY_MS: i64 = 1200;

// ---- Tutorial progress on the account (SPEC §9.10, R320) ----
// The lessons are the client's (`apps/web/src/tutorial/lessons.ts`); the server stores ids it does not
// interpret, so these only bound what one account can hold.

/// R320: the most completed-lesson ids one account keeps. The path has five lessons (R2205003): room to
/// grow without a server change, and a bound on a body of junk ids. Mirrored in `app.settings` (0011).
pub const TUTORIAL_LESSONS_MAX: usize = 32;
/// R320: the longest lesson id the server accepts, in characters; an id is a lower-case slug (`basics`).
/// Mirrored in `app.settings` (0011).
pub const TUTORIAL_LESSON_ID_MAX_LENGTH: usize = 40;

// ---- Player settings on the account (SPEC §9.1, R633, R634) ----
// The settings are the client's (`apps/web/src/settings/`); the server stores groups of flat values it
// does not interpret, so these only bound what one account can hold.

/// R633: the most setting groups one account keeps (the client has five: gameplay, audio, effects, card
/// display and card cosmetics, R1295000). Mirrored in `app.settings` (0018).
pub const PLAYER_SETTINGS_GROUPS_MAX: usize = 8;
/// R633: the most settings in one group.
pub const PLAYER_SETTINGS_KEYS_MAX: usize = 32;
/// R633: the longest group id or setting name, in characters (camelCase or kebab-case words).
pub const PLAYER_SETTINGS_NAME_MAX_LENGTH: usize = 40;
/// R633: the most text one account's stored groups may come to, in bytes: well over four groups of a
/// dozen settings, it bounds a body of junk. Mirrored in `app.settings` (0018).
pub const PLAYER_SETTINGS_BYTES_MAX: usize = 4096;

// ---- Public card and player statistics (SPEC §9.11, R654) ----

/// R654, amended by R1367000: the live games a card's stats window logs before its public figures are
/// live-only. The engine's, as is the window that applies it (`jackioh_engine::wire::stats::window`).
pub use jackioh_engine::config::PUBLIC_STATS_MIN_LIVE_GAMES;

/// §9.11 (R377): the fewest in-deck games a card needs before `jackioh-server balance-watch` may flag it.
/// Above `CARD_STATS_MIN_SAMPLE` (20): a card under 20 games is listed as not enough games, one with 20–39
/// shows its figures as watched; neither is flagged. The same 55% is noise at 20 games and a signal at
/// hundreds, so the flag reads a z-score against 50% (draws count as not won), not a win-rate cut-off.
pub const BALANCE_WATCH_MIN_GAMES: i64 = 40;
/// §9.11 (R377): the |z-score| against 50% at and above which `balance-watch` flags a card with at least
/// `BALANCE_WATCH_MIN_GAMES` in-deck games as too strong or too weak. Advisory: it files nothing.
pub const BALANCE_WATCH_Z_THRESHOLD: f64 = 2.5;
/// §9.11 (R377): the |played delta| (played win rate minus drawn-but-not-played, in fraction points) at
/// and above which `balance-watch` flags a card with `BALANCE_WATCH_MIN_GAMES` in-deck games, whatever its
/// win rate. A big gap marks a card the AI pilot cannot use (trap timing, hand-dump spells), so the flag
/// asks for live human games, not a change.
pub const BALANCE_WATCH_PLAYED_DELTA_THRESHOLD: f64 = 0.15;

/// R654: the card statistics filters' top cost bucket, "6+" (6 or more), as the deckbuilder's CURVE_TOP.
pub const CARD_STATS_CURVE_TOP: i32 = 6;

/// Cache-Control max-age, in seconds, of the public card statistics endpoints. R5274000: five minutes, so
/// a deploy's patch shows within them, while the server keeps its own figures
/// `CARD_STATS_CACHE_TTL_SECONDS`.
pub const CARD_STATS_MAX_AGE_SECONDS: i64 = 300;

/// How long the server keeps the card statistics' snapshot and every figure cut from it, from when its load
/// finished (R978000, R3067000, R5245000). R5274000: six hours, as each reload read about 120 MiB of
/// `card_totals` and ran staging through its Disk IO budget, and a read past this answers at once with
/// what is held (R5245000), so a longer time costs only the figures' age. A dev account's Fetch live
/// (`POST /api/dev/stats-refresh`) lets them go at once.
pub const CARD_STATS_CACHE_TTL_SECONDS: i64 = 21_600;

/// R4677000: after every patch of the newest patch's line (its `major.minor`), how many of the line
/// before's newest patches anyone but a dev account may read on `/stats`.
pub const PUBLIC_STATS_PATCHES_LINE_BEFORE: usize = 2;

/// R4677000: how many of the newest patches anyone but a dev account may always read on `/stats`, when
/// that is more than the newest line's patches and `PUBLIC_STATS_PATCHES_LINE_BEFORE` more.
pub const PUBLIC_STATS_PATCHES_NEWEST: usize = 5;

/// R5245000: how long past its time a kept card statistic no read renewed stays served while its next one
/// is worked out (`api::stats::kept_cell`). A read within it answers at once with what is held; one after
/// it waits for its figures, as the first read after a boot does.
pub const CARD_STATS_KEPT_IDLE_SECONDS: i64 = 3600;

/// R978000, R2491000: how many computed reports each of the card statistics' kept stores
/// (`api::stats::KeptReports`) holds, each for `CARD_STATS_CACHE_TTL_SECONDS`; another drops the oldest.
/// The card drill-down keeps at most 24 however many patches ship, so the bound holds down the list
/// route's windowed reports, one per patch, `?source=`, `?pilot=` and `?mode=` asked for.
pub const CARD_STATS_KEPT_REPORTS: usize = 256;

/// R654: how many co-played cards a card's drill-down (`GET /api/stats/cards/:id`) lists, most games first.
pub const CARD_STATS_CO_PLAYED_TOP: usize = 10;

// R5387000: a card's totals keep `CO_PLAYED_KEPT` co-played cards, so the list never asks for more.
const _: () = assert!(CARD_STATS_CO_PLAYED_TOP <= jackioh_engine::config::CO_PLAYED_KEPT);

/// R5366000: the swing buckets a `card_tallies` sums column holds a slot pair for on each side of the first
/// turn, `-N..=-1` and `1..=N` (R4552001's `swing_bucket`). Migration 0106's back-fill writes 10, so a
/// change of the engine's bound is a migration rewriting the columns as well as a change here.
pub const CARD_TALLIES_SWING_BUCKETS: i32 = 10;

// R5366000: the layout holds every bucket the engine counts, and no other.
const _: () = assert!(CARD_TALLIES_SWING_BUCKETS == jackioh_engine::config::SWING_TURN_BUCKETS);

/// R5366000: a `card_tallies` sums column's length (`card_tallies_<col>_check`): `[turns, Σq]` for each
/// bucket from `-N` to `N` but 0, then the three `moments` and the `cluster` (R4552001's `SwingSums`).
pub const CARD_TALLIES_SWING_SLOTS: usize = 4 * CARD_TALLIES_SWING_BUCKETS as usize + 4;

/// R5368000: how many versions one pass of the retention loop rolls up (`api::stats::roll_up_totals`),
/// oldest first, each in its own transaction. Each reads back its version's drill-down counts (about 6 MB
/// on staging) and the rolled rows they add into, so the cap bounds a pass's time and the database's
/// egress; a first deploy's backlog (about 260 versions) rolls up in some thirteen hourly passes.
pub const STATS_ROLL_UP_VERSIONS_PER_PASS: usize = 20;

/// R4681001: how many entries each of the Hall of Fame's four lists (`GET /api/stats/hall-of-fame`) holds.
pub const HALL_OF_FAME_LIST_LEN: usize = 10;

/// R1583000: how long, in seconds, the server keeps the play rates (`GET /api/stats/play-rates`) before
/// re-reading them off the totals, and the `Cache-Control` max-age it answers with.
pub const PLAY_RATES_REFRESH_SECONDS: i64 = 3600;

/// R1583000: the human live seats that must have held a card before its play rate is listed.
pub const PLAY_RATES_MIN_GAMES: i64 = 20;

/// R1935000: the workflow whose runs `/stats`'s Daily runs tab lists (`GET /api/stats/ci`), the daily super
/// run, read in `GITHUB_ISSUES_REPO`'s repository.
pub const CI_RUNS_WORKFLOW: &str = "super.yml";

/// R1935000: the branch whose runs of `CI_RUNS_WORKFLOW` the tab lists.
pub const CI_RUNS_BRANCH: &str = "main";

/// R1935000: how many runs the tab lists, newest first: two weeks of daily runs.
pub const CI_RUNS_LISTED: usize = 14;

/// R1935000: how long, in seconds, the server keeps GitHub's answer, the `Cache-Control` max-age it answers
/// with and how often the open tab asks again. Without a token GitHub allows one address 60 requests an
/// hour; this reads the runs at most 30 times.
pub const CI_RUNS_CACHE_TTL_SECONDS: i64 = 120;

/// R1935000: the most jobs one read of a run attempt takes, GitHub's largest page.
pub const CI_RUNS_JOBS_PAGE: usize = 100;

/// GitHub's REST API, which the daily runs are read through.
pub const CI_RUNS_API_URL: &str = BUG_REPORT_API_URL;

/// How long one request to GitHub for the daily runs may take before the read fails.
pub const CI_RUNS_TIMEOUT_MS: u64 = 10_000;

/// R1044000: how many game records one transaction folds into the totals, in `stats-import` and in
/// `stats-fold` (or the retention loop). A batch rewrites each card row it touches once, so a bigger one
/// rewrites fewer rows per record; 500 keeps a transaction to a few seconds of the box's day of games.
pub const STATS_FOLD_BATCH_RECORDS: usize = 500;

/// Cache-Control max-age, in seconds, of the public player statistics endpoints.
pub const PLAYER_STATS_CACHE_TTL_SECONDS: i64 = 60;

/// The most players a page of GET /api/stats/players returns.
pub const PLAYER_STATS_PAGE_LIMIT: usize = 50;

/// The most text one account's stored player statistics JSON may come to, in bytes, bounding the request
/// body and the stored payload (R1142000: 771 entries at four-digit counters came to 67,445 bytes).
pub const PLAYER_STATS_BYTES_MAX: usize = 131_072;

// ---- Play telemetry (SPEC §9.11, R1442): how humans pace their moves, for the ladder bots ----

/// R1442: the fewest human think times a bucket needs before `jackioh-server timing-fit` fits it.
pub const TIMING_FIT_MIN_SAMPLES: usize = 30;

// R639000: the rest of a person's habits a ladder bot copies, each a row `jackioh-server timing-fit`
// prints from the telemetry and a person pastes over the row here. A row with `samples: 0` is a hand-set
// prior, kept until a fit with `TIMING_FIT_MIN_SAMPLES` behind it replaces it.

/// R639000: the quantiles of the observed delays an emote delay window runs between.
pub const TIMING_FIT_DELAY_QUANTILES: (f64, f64) = (0.1, 0.9);

/// R639000: the quantile of the turns people conceded on that a concession's `min_turn` is.
pub const TIMING_FIT_CONCEDE_TURN_QUANTILE: f64 = 0.1;

// ---- Ladder bots (SPEC §9.5, §9.12, R1453, R1454, R1451, R1452) ----
// What a bot decides, and so its numbers, is `crates/shared/src/config.rs`'s, re-exported at the top of
// this file; here is the server's own: the calibration's, the pool's refresh and the stale start.

/// R748000: games each pair of strengths plays in a calibration. At 40 the five strengths' offsets carried
/// errors of about 28 Elo, wider than the gaps between three of them.
pub const BOT_CALIBRATION_GAMES_PER_PAIR: usize = 100;
/// R748000: the fewest games a pair plays, and the fewest rated games against people the live anchor
/// read accepts.
pub const BOT_CALIBRATION_MIN_GAMES: usize = 30;
/// R748000: drawn games added to each pair's tally and to the live read, so a sweep (every game won by one
/// side) fits to a finite offset.
pub const BOT_CALIBRATION_PRIOR_GAMES: f64 = 1.0;
/// R748000: minorization-maximization steps of the Bradley-Terry fit.
pub const BOT_CALIBRATION_FIT_ITERATIONS: usize = 1000;
/// R748000: halvings of the live anchor's search for the rating that matches the score.
pub const BOT_CALIBRATION_BISECTIONS: usize = 100;
/// R748000: how far past the opponents' lowest and highest rating that search looks, in rating points.
pub const BOT_CALIBRATION_SEARCH_SPAN: f64 = 2000.0;
/// R748000: moves a calibration game plays before it is left out as unfinished.
pub const BOT_CALIBRATION_MAX_ACTIONS: usize = 3000;
/// R748000: actions one turn may take before its game is left out as unfinished. A calibration game has no
/// acting clock (R79), and a turn this long is a loop each step of which costs more: a University
/// (Meditative 97.6) that Buffs itself raises its own "Activate N". Of 100 games sampled, the longest turn
/// took 20 actions.
pub const BOT_CALIBRATION_MAX_TURN_ACTIONS: usize = 30;
/// R1560000: the deviation each AI promotion adds to a ladder bot's rating (`jackioh-shared`'s).
pub use jackioh_shared::config::BOT_PROMOTION_DEVIATION_BOOST;

/// R1454: how often the server sizes the pool again (and once as it boots).
pub const BOT_POOL_REFRESH_INTERVAL_SECONDS: i64 = 3600;
/// R1555000: the rated wins a grinder needs while grinding to step up one strength.
pub const BOT_GRIND_STEP_GAMES: i32 = 10;
/// R1555000: the most matches between two bots that are live at once.
pub const BOT_VS_BOT_MAX_LIVE: usize = 1;
/// R1989000: the stream label the seat coin is drawn on. Every 1v1 door seats its two profiles by one draw
/// of the match or series seed on `{seed}:seats` at cursor 0, beside the dealt-deck streams
/// (`{seed}:p1-deck`, R258) and the emote stream (`{seed}:emotes:{seat}`, R1341), so a fixed seed always
/// seats the same way and a replay folds unchanged.
pub const SEAT_COIN_LABEL: &str = "seats";
/// R1454: how old a match a bot was claimed for may be and still be `open` (claimed, never started) before
/// the queue's sweeper frees the bot and its player and discards it: a start a crash or restart cut off.
/// A start that goes on takes milliseconds.
pub const BOT_STALE_START_SECONDS: i64 = 60;

// ---- Ladder bots' cosmetics (SPEC §14.2, R1834005, R1834006) ----
// A bot wears a loadout drawn as a person's from a wardrobe drawn from the pool's seed, so its seat looks
// like a person's (R1452) while it owns nothing (R1454). The draw, its fits and priors are
// `jackioh-shared`'s (`bots::cosmetics`), re-exported above; the fits are pasted by hand from
// `jackioh-server cosmetics-fit` into `crates/shared/src/config.rs`. Only that command's window is here.

/// R1834006: how far back `cosmetics-fit` reads people's frozen loadouts, in days.
pub const BOT_COSMETIC_FIT_WINDOW_DAYS: i64 = 90;

// ---- Derived millisecond helpers, since timers (`tokio::time`) take milliseconds ----

/// R79: `TURN_CLOCK_SECONDS` in milliseconds.
pub const TURN_CLOCK_MS: i64 = TURN_CLOCK_SECONDS * 1000;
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
// SPEC S7 (Play together): friends, blocks, presence, challenges, watching and chat. PUBLIC: the client
// reads the heartbeat, the poll, the chat's caps and a challenge's life.

/// B43: friend requests one account may send in an hour; the next is 429.
pub const FRIEND_REQUESTS_PER_HOUR: usize = 20;
/// R4008001: friend requests one address (R190) may send in an hour across its accounts; the next is 429.
pub const FRIEND_REQUESTS_PER_ADDRESS_PER_HOUR: usize = 60;
/// B43: friends one account may hold; a request or an accept past it is 409 `friend_cap`.
pub const MAX_FRIENDS: i64 = 200;
/// B47: a friend is online while their last heartbeat is at most this old.
pub const PRESENCE_TTL_MS: i64 = 90_000;
/// B47, R3210000: how long a signed-in client goes with no signed-in request before it sends
/// `POST /api/presence`: half the TTL, so one lost beat never shows a friend offline.
pub const PRESENCE_HEARTBEAT_MS: i64 = 45_000;
/// R3210000: the least time between two writes of one account's presence row by the router's touch on
/// every signed-in request. A client sends something every PRESENCE_HEARTBEAT_MS, so two writes are at
/// most this plus a heartbeat apart, under PRESENCE_TTL_MS: a friend never flickers offline.
pub const PRESENCE_TOUCH_EVERY_MS: i64 = 30_000;
const _: () = assert!(PRESENCE_TOUCH_EVERY_MS + PRESENCE_HEARTBEAT_MS < PRESENCE_TTL_MS);
/// B49: how long a challenge, and the room it opened, stays open unanswered.
pub const CHALLENGE_TTL_MS: i64 = 120_000;
/// B50: how far behind the live game a watcher's view runs: enough that a watcher cannot coach the
/// moment, while it feels live.
pub const SPECTATE_DELAY_MS: i64 = 5_000;
/// B50: watchers one live match may hold at once.
pub const SPECTATORS_PER_MATCH: usize = 8;
/// R2990001: the emoji in a watcher's emote hand, dealt from the match seed and the watcher's account,
/// with no voice line (one would sound like a player speaking).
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
/// How far into the future a chat cursor timestamp may reach before it is refused as malformed: one day
/// tolerates client clock drift, and refuses timestamps past any real message before PostgreSQL's
/// to_timestamp errors.
pub const CHAT_CURSOR_FUTURE_MAX_MS: i64 = MS_PER_DAY;
/// B52: the most shares one `GET /api/replays/shared` lists, newest first, bounded like the friends
/// (`MAX_FRIENDS`) and a chat page (`CHAT_PAGE`), whose fifty it takes.
pub const SHARED_REPLAYS_LIST_MAX: i64 = 50;
/// R3732000: the most opponents `GET /api/friends/recent` lists, newest first: a screen of rows, so
/// Recently played stays a glance, not a history.
pub const RECENT_OPPONENTS_MAX: usize = 20;
/// R3732000: the newest games `GET /api/friends/recent` reads to find them, ranked ones included (then
/// left out): one bounded query whatever the account's history.
pub const RECENT_OPPONENTS_SCAN: i64 = 50;
/// B58: how often an open chat panel reads its conversation again, while the tab's `/ws/social` is
/// down (R3214000).
pub const CHAT_POLL_MS: i64 = 4_000;
/// §9.4: how often a signed-in client re-reads its unread counts and challenges (the challenge toast, on
/// every screen, and Play together): a challenge lives CHALLENGE_TTL_MS, so this shows one within a
/// twelfth of its life. The friends list is read once a heartbeat (PRESENCE_HEARTBEAT_MS), the pace a
/// status changes at. It runs only while the tab's `/ws/social` is down (R3214000).
pub const SOCIAL_POLL_MS: i64 = 10_000;
/// R3214000: how often an open `/ws/social` re-checks its session as the upgrade did (the token, the
/// profile, §9.4's gate), so a session the provider ended (R194) or an account banned while the socket is
/// open is cut off within one R194 window, as a polling tab is. At most `AUTH_SESSION_LIVE_CACHE_SECONDS`.
/// Server-only.
pub const SOCIAL_SESSION_CHECK_SECONDS: i64 = AUTH_SESSION_LIVE_CACHE_SECONDS;
const _: () = assert!(SOCIAL_SESSION_CHECK_SECONDS <= AUTH_SESSION_LIVE_CACHE_SECONDS);
/// R3214000: the `/ws/social` sockets one account may hold, one per signed-in tab; the next is refused
/// with 4403 "too many open tabs". A person seldom keeps more tabs open, and a tab past it still reads by
/// its polls. Server-only.
pub const SOCIAL_SOCKETS_PER_ACCOUNT: usize = 5;
/// §9.5, §9.8: challenges one account may send in an hour; the next is 429. Each opens a room and a toast
/// on the friend's screen, so this bounds a create-and-cancel loop: one every two minutes, a challenge's
/// whole life, for an hour.
pub const CHALLENGES_PER_HOUR: usize = 30;
/// R4391000: replay shares one account may make in an hour, every attempt counted (a re-share too); the
/// next is 429. A share tells the friend by a feed row and a toast, so a loop is bounded as challenges
/// are, at `CHALLENGES_PER_HOUR`'s number. Server-only.
pub const REPLAY_SHARES_PER_HOUR: usize = 30;
// NOT IN SPEC: how often the challenge sweeper deletes lapsed challenges. A lapsed one is already shut
// (its room expired with it, the reaper takes the room's row, no read lists it), so the sweep only removes
// rows; ten seconds keeps none much past CHALLENGE_TTL_MS for one cheap delete.
pub const CHALLENGE_SWEEP_INTERVAL_SECONDS: i64 = 10;
// ---- end Social ----
// ---- Notifications: the in-game feed kept until read ----
/// R4039000: the feed's rows one account keeps; writing one more deletes its oldest past this: weeks of a
/// busy player's daily games and friends, and every page read stays small. Server-only.
pub const NOTIFICATIONS_KEEP: i64 = 100;
/// R4039000: how old a feed row gets before the daily sweep deletes it, read or not. A month: a daily
/// game's longest time per move is two weeks, so a row outlives the move it told of. Server-only.
pub const NOTIFICATIONS_KEEP_DAYS: i64 = 30;
/// R4039000: the rows `GET /api/notifications` answers when it names no `limit`: the inbox's Recent
/// section before "Show older". Server-only.
pub const NOTIFICATIONS_PAGE: i64 = 20;
/// R4039000: the most rows one `GET /api/notifications` answers; a larger `limit` is 400. Server-only.
pub const NOTIFICATIONS_PAGE_MAX: i64 = 50;
const _: () =
    assert!(NOTIFICATIONS_PAGE <= NOTIFICATIONS_PAGE_MAX && NOTIFICATIONS_PAGE_MAX <= NOTIFICATIONS_KEEP);
// ---- end Notifications ----
// ---- Duos co-op ----
// SPEC S6: the Duos co-op rooms and their four-seat actor (`src/duos/`). All but `DUOS_AI_BUDGET` are
// exported to `serverConfig.ts`: the co-op board renders the same clocks and the ping wheel the same
// limits. The disconnect grace is the 1v1's `DISCONNECT_GRACE_SECONDS`.

// S6, B38, B2, B36: the co-op match's clocks and its AI's pace are the match host's
// (`jackioh_shared::host::duos`): the pure machine decides with them.
pub use jackioh_shared::config::{
    DUOS_AI_STEP_DELAY_MS, DUOS_MULLIGAN_CLOCK_MS, DUOS_PROMPT_CLOCK_MS, DUOS_ROUND_CLOCK_MS,
};
/// R2575000: the search budget of each AI-played Duos seat (`duos::actor`, cut short at
/// `BOT_DECISION_DEADLINE_MS`): the practice AI's before it doubled, so the server's work per AI step
/// does not double. Raising it is a person's call. Only the server reads it.
pub const DUOS_AI_BUDGET: jackioh_ai::SearchBudget = jackioh_ai::SearchBudget {
    nodes: 600,
    lethal_nodes: 150,
    determinizations: 3,
    beam_width: 4,
    root_branching: 20,
    branching: 6,
    max_depth: 8,
    finalists: 3,
};
/// S6, B34: how long an unjoined co-op room stays open.
pub const DUOS_ROOM_TTL_MS: i64 = 600_000;
/// S6, B39: the pings one seat may send inside `PING_RATE_WINDOW_MS`; the rest are dropped silently.
pub const PING_RATE_LIMIT: usize = 5;
/// S6, B39: the sliding window `PING_RATE_LIMIT` is counted over.
pub const PING_RATE_WINDOW_MS: i64 = 3_000;
/// S6, B64: how long the board marks a pinged card.
pub const PING_SHOW_MS: i64 = 2_500;
// ---- end Duos co-op ----

// ---- The collection economy (SPEC §14) ----
// PUBLIC: the client reads prices, pity counters, bars, tracks and quests from these, so every one is
// exported to `serverConfig.ts` by `tests/export_config.rs` (CLAUDE.md rules 7, 9). SPEC §14's table lists
// every constant; where it leaves a value to derive, the note says how. No drop rate is tuned: every drop
// is a tiered roll on a weight table (R1339000), and the seeded simulation in
// `crates/shared/src/economy/math.rs` only reports what pity adds (R1339001) and derives both bars'
// points-per-duplicate from their target packs.

// The rolls' numbers (the drop tables, pity, the token bars, the cosmetic packs, the track curve) are
// `jackioh_shared::config`'s: the pure economy decides with them.
pub use jackioh_shared::config::{
    CARD_TIER_WEIGHTS, CARD_TOKEN_BAR_SIZE, CHASE_SHARD_PACKS, COSMETIC_PACK_FLOOR_RARITY,
    COSMETIC_PACK_SLOTS, COSMETIC_TIER_WEIGHTS, COSMETIC_TOKEN_BAR_SIZE_EPIC,
    COSMETIC_TOKEN_BAR_SIZE_LEGENDARY, COSMETIC_TOKEN_BAR_SIZE_PACK, COSMETIC_TOKEN_BAR_SIZE_RARE,
    COSMETIC_TOKEN_CYCLE, CosmeticTokenStep, GLOBAL_COSMETIC_FLOOR_RARITY, GLOBAL_COSMETIC_ROLL_WEIGHT,
    GLOBAL_PACK_NAME, LEVEL_SKIP_WEIGHT, OFFER_SAMPLE_PERCENT_SCALE, PACK_FLOOR_RARITY, PACK_FLOORED_SLOT,
    PACK_SLOTS, PACK_UNOWNED_WEIGHTS, PITY_EPIC_PACKS, PITY_LEGENDARY_PACKS, PITY_MYTHIC_PACKS,
    PLAYER_SETTINGS_TEXT_MAX_LENGTH, PackUnownedWeights, RarityPoints, SET_TRACK_XP_PER_LEVEL,
    TIER_WEIGHT_TOTAL, TierWeights, VERSION_OFFER_MIN_CARDS, VERSION_OFFER_MIN_PER_SET,
};
// What a finished game pays and how a quest moves (the Jlore and XP rates, the daily cap, the track
// levels, the quest rhythm and the day) are `jackioh_shared::config`'s: the pure economy decides with them.
pub use jackioh_shared::config::{
    FLEET_TRACK_DECK_SHARE, FLEET_TRACK_LEVELS, FLEET_TRACK_NEXT_REWARDS_SHOWN, FLEET_TRACK_XP_DAILY_MAX,
    FLEET_TRACK_XP_PER_LAUNCH, FLEET_TRACK_XP_PER_LEVEL, FLEET_TRACK_XP_PER_PIECE_FUSED,
    FLEET_TRACK_XP_PER_STINKYSCAPE_PLAY, FLEET_TRACK_XP_STINKYSCAPE_WIN, JLORE_CONQUEST_LOSS,
    JLORE_CONQUEST_WIN, JLORE_COOP_LOSS, JLORE_COOP_WIN, JLORE_GAMES_DAILY_CAP, JLORE_LADDER_LOSS,
    JLORE_LADDER_WIN, JLORE_PRACTICE_LOSS, JLORE_PRACTICE_WIN, JLORE_UNRANKED_LOSS, JLORE_UNRANKED_WIN,
    QUEST_JLORE_MAX, QUEST_JLORE_MIN, QUEST_MAX_HELD, QUEST_REPLACES_PER_DAY, QUEST_XP_PER_JLORE,
    SET_TRACK_FIRST_LEVEL, SET_TRACK_LEVELS, SET_TRACK_UNLOCK_LEVEL, XP_COOP_SCALE, XP_GAME_CAP,
    XP_LADDER_TARGET_MEAN, XP_PER_ACTION, XP_PRACTICE_SCALE, XP_WIN_BONUS,
};
/// §14.3: the Jlore a card pack costs, five ladder wins.
pub const PACK_PRICE_JLORE: i32 = 100;
/// §14.3, R3212000: the most packs one Open all (`POST /api/packs/open-all`) opens. Each pack writes about
/// seven ledger rows, each carrying its opening's log (tens of KB) as its `ref`, bound in one statement
/// per ledger, so twenty keeps a statement to a few MB; a player holding more presses again.
pub const PACKS_OPEN_ALL_MAX: usize = 20;
/// §14.14, R3013000: the total plays of one card from hand, in games that pay rewards, reaching each of its
/// proficiency levels, lowest first: the first in a game or two, the last a season's commitment to one
/// card. Level n unlocks stamp n (R3013001).
pub const PROFICIENCY_LEVEL_PLAYS: [i64; 5] = [3, 15, 40, 100, 200];
/// §14.14, R3013000: a card's proficiency levels, one stamp each (R3013001).
pub const PROFICIENCY_LEVELS: usize = PROFICIENCY_LEVEL_PLAYS.len();
/// §14.8: how long a practice seed waits to be claimed, in seconds: an hour outlasts any game without
/// holding seeds.
pub const PRACTICE_SEED_TTL_SECONDS: i64 = 3600;
/// §14.11, R2124000: hours a spend's idempotency key and its answer are kept before the retention loop
/// sweeps them: a day outlasts any retry after a slow answer (`API_REQUEST_TIMEOUT_SECONDS`) while keeping
/// the table to a day of spends.
pub const IDEMPOTENCY_KEY_TTL_HOURS: i64 = 24;
/// §14.11, R2378000: how many of one account's economy requests run at once: its spends (a pack bought or
/// opened, a token redeemed, a cosmetic pack opened, a chase bought) and the other routes that write under
/// its economy lock (a card's picks saved or uploaded, a practice seed asked for or given back, a quest
/// replaced). One sent while they run waits its turn in this process, holding no database connection, so a
/// burst of presses cannot hold the pool's connections waiting on the account's economy lock.
pub const ECONOMY_SPENDS_RUNNING_MAX: usize = 1;
/// §14.11, R2378000: how many of one account's economy requests may wait behind the running ones; one past
/// it is refused at once with 429 and writes nothing. Four cover a person's tabs and devices pressing
/// together; a script's burst is refused.
pub const ECONOMY_SPENDS_WAITING_MAX: usize = 4;
/// §14.11, R2378000: the wait a spend refused past `ECONOMY_SPENDS_WAITING_MAX` states (`retryAfterMs`,
/// R192).
pub const SPEND_BUSY_RETRY_AFTER_MS: i64 = 1_000;
/// §14.8, R1483000, R3500001: how many practice seeds an account holds at once, each unclaimed or claimed
/// and not yet settled (paid or refused), issued within `PRACTICE_SEED_TTL_SECONDS`; a request past it is
/// refused and issues nothing. Bounds one account's place in the claim queue
/// (`PRACTICE_VERIFY_CONCURRENCY`): a claim waiting for its check keeps its place.
pub const PRACTICE_SEEDS_OPEN_MAX: i64 = 3;
/// §14.8: how many practice claims the server verifies at once, each a fold of the game's log off the
/// runtime (`economy::practice`, R2560000). A claim past it waits for one to finish; none is dropped. Two
/// keep the blocking pool free for the live matches' folds.
pub const PRACTICE_VERIFY_CONCURRENCY: usize = 2;
/// §14.8, R1688000: how many times the server tries a passed practice claim's pay (its rewards and last
/// board, one transaction) before it answers an error. Each try is the whole transaction, so a failed one
/// pays nothing and the next pays once; the seed stays burned whatever happens (R1303001). Three tries
/// outlast a blip in the store, as R1437's do.
pub const PRACTICE_PAY_ATTEMPTS: usize = 3;
/// §14.8, R1688000: the wait before the second try at a practice claim's pay, doubled before each later
/// one (250 ms, then 500 ms), as `MATCH_RECORD_RESULT_BACKOFF_MS`.
pub const PRACTICE_PAY_BACKOFF_MS: i64 = 250;
/// §14.8, R2422000: how long a practice claim may stay unsettled (neither paid nor refused) after it burned
/// its seed before the retention loop settles it: a claim whose every pay try failed, or whose server
/// stopped under it. Well past a live settle (a verification permit's wait, the check, the pay's tries),
/// so the sweep seldom meets a claim a live settle still works on, and skips one it does (R3500001).
pub const PRACTICE_SETTLE_GRACE_SECONDS: i64 = 10 * 60;

// ---- Economy (SPEC §14) ----

/// §14.12: the server's switch for the economy (R1310000): finished games pay (R1302006), quests arrive
/// (R1304002) and the client prints a full art only on its owner's own copies (R1313000). Exported to
/// `serverConfig.ts`.
pub const ECONOMY_LIVE: bool = true;

// ---- News (SPEC §14.13) ----

/// §14.13, R2875001: how many days a news entry lives after its `postedAt`, on the server's clock: past
/// them it leaves `GET /api/news` and its reward can no longer be claimed. Exported to `serverConfig.ts`.
pub const NEWS_TTL_DAYS: i64 = 14;
/// §14.13: the most sentences a news entry's summary holds (`economy::news::parse` refuses more).
pub const NEWS_SUMMARY_MAX_SENTENCES: usize = 2;
/// §14.13, R2875003: the Jlore a news entry's Jlore reward pays, a ladder win's worth (`JLORE_LADDER_WIN`),
/// since patches ship several a day. Exported to `serverConfig.ts`.
pub const NEWS_REWARD_JLORE: i64 = 20;
/// §14.13, R2875003: the unopened card packs a news entry's card pack reward adds. Exported to
/// `serverConfig.ts`.
pub const NEWS_REWARD_CARD_PACKS: i64 = 1;
/// §14.13, R2875003: the card tokens a news entry's card token reward adds. Exported to `serverConfig.ts`.
pub const NEWS_REWARD_CARD_TOKENS: i64 = 1;
/// §14.13, R2875003: the cosmetic tokens of its tier a news entry's cosmetic token reward adds. Exported.
pub const NEWS_REWARD_COSMETIC_TOKENS: i64 = 1;
/// §14.13, R2875003: the unopened cosmetic packs a news entry's cosmetic pack reward adds. Exported.
pub const NEWS_REWARD_COSMETIC_PACKS: i64 = 1;

/// §14.12, R1310000, R1705002: the starter cards a new account owns on becoming active (R111): the 50
/// cards of the three practice presets (`apps/web/src/practice/decks.ts`), so it can queue any of them.
/// `seed-catalog` writes them to `app.settings.starter_cards`, which migration 0050's launch grant reads,
/// and the in-memory store reads them here; migration 0055 adds the eleven the presets gained at 25 cards
/// and grants them to every active account. Exported to `serverConfig.ts`.
pub const STARTER_CARDS: &[&str] = &[
    "core-001", "core-002", "core-003", "core-004", "core-005", "core-008", "core-009", "core-010",
    "core-011", "core-012", "core-013", "core-014", "core-015", "core-016", "core-019", "core-020",
    "core-025", "core-030", "core-031", "core-032", "core-034", "core-035", "core-036", "core-037",
    "core-041", "core-043", "core-044", "core-045", "core-047", "core-049", "core-053", "core-054",
    "core-056", "core-058", "core-061", "core-063", "core-066", "core-067", "core-068", "core-069",
    "core-070", "core-072", "core-073", "core-074", "core-077", "core-080", "core-081", "core-088",
    "core-089", "core-091",
];

// ---- Dev accounts (SPEC §14.10) ----

/// §14.10, R1300000: the environment variable listing the dev accounts, comma-separated profile ids
/// (`env.rs` reads it at boot, `seed-catalog` for R1300001's exemption). A name, never exported: the
/// client learns only whether its own caller is one (`isDev`).
pub const DEV_PROFILE_IDS: &str = "DEV_PROFILE_IDS";
/// §14.10, R3074000: the environment variable for the dev dashboard's strict mode, `on` or `off`, unset
/// meaning `on`. Strict, every `/api/admin/*` route needs the two-step code (`aal2`) and a hand-set rating
/// is off the public ladder until reset (R3074001). Production leaves it unset; staging's `wrangler.jsonc`
/// vars and end-to-end mode set `off`. A name, never exported.
pub const DEV_STRICT: &str = "DEV_STRICT";
/// §14.10, R3074000: the most Jlore one `POST /api/dev/jlore` gives. Exported to `serverConfig.ts`.
pub const DEV_JLORE_PER_REQUEST_MAX: i64 = 1_000_000;
/// §14.10, R3074000: the most XP one `POST /api/dev/xp` gives a track. Exported to `serverConfig.ts`.
pub const DEV_XP_PER_REQUEST_MAX: i64 = 1_000_000;
/// §14.10, R3074001: the lowest rating a dev account may hand-set itself on a ladder. Exported.
pub const DEV_RATING_MIN: f64 = 100.0;
/// §14.10, R3074001: the highest rating a dev account may hand-set itself on a ladder, past every bot's
/// (`SKILL_ELO_TABLE`). Exported.
pub const DEV_RATING_MAX: f64 = 3000.0;
/// §14.10, R3074000: the page size of `GET /api/admin/audit`, newest matching rows first, `nextBeforeId`
/// naming the next older page's cursor.
pub const ADMIN_AUDIT_PAGE: i64 = 200;
/// §14.13, R3074003: the newest posts `GET /api/admin/news` answers, taken down or not.
pub const NEWS_POSTS_PAGE: i64 = 100;
/// §14.13, R3074003: the most characters a post's title holds. Exported to `serverConfig.ts`.
pub const NEWS_POST_TITLE_MAX_CHARS: usize = 80;
/// §14.13, R3074003: the most characters a post's summary holds. Exported to `serverConfig.ts`.
pub const NEWS_POST_SUMMARY_MAX_CHARS: usize = 400;

// ---- The match actor's speed ----
// `tests/actor/perf.rs`, daily: bot-against-bot matches at once through the match actor on the in-memory
// store. No R-row; never exported.

/// The matches the daily perf test plays at once.
pub const SERVER_PERF_MATCHES: usize = 16;
/// The matches the per-pull-request smoke test plays at once, so the harness keeps working.
pub const SERVER_PERF_SMOKE_MATCHES: usize = 2;
/// The worker threads of the perf tests' runtime: a GitHub `ubuntu-latest` runner's four vCPUs.
pub const SERVER_PERF_WORKER_THREADS: usize = 4;
/// The most actions a perf match takes before its test fails it as a stall (golden's `STEP_CAP`, §13.1).
pub const SERVER_PERF_ACTION_CAP: usize = 3_000;
/// The most the median action may take, in ms, from `submit` to its answer (sent after the actor pushed
/// both seats' views), at `cargo test`'s profile: 5x the worst of eleven medians (88.6 to 98.75 ms on a
/// 4-vCPU GitHub ubuntu runner, `SERVER_PERF_MATCHES` at once), rounded up to two significant figures.
/// The in-memory store's transactions take one lock and copy every table (`db/fake.rs`), so the matches
/// queue on it: a run kept about 1.3 of the 4 cores busy.
pub const SERVER_PERF_BROADCAST_MS_BUDGET: f64 = 500.0;
/// The fewest matches per second the actor must finish, `SERVER_PERF_MATCHES` at once, at `cargo test`'s
/// profile: the least of the same eleven runs (0.86 to 0.97 a second) divided by 5, rounded down.
pub const SERVER_PERF_MATCHES_PER_SECOND_FLOOR: f64 = 0.17;

// ---- Daily games (SPEC §9.13): the sweep, the player mail and Web Push ----
// The clock's and the notification decision's numbers are `jackioh_shared::config`'s, re-exported here.

pub use jackioh_shared::config::{
    DAILY_CHALLENGE_TTL_DAYS, DAILY_EMAIL_MIN_GAP_HOURS, DAILY_MAX_ACTIVE_GAMES, DAILY_RECENT_FINISHED,
    DAILY_REMINDER_HOURS, DAILY_SEEK_TTL_DAYS, DAILY_TIME_PER_MOVE_DAYS, DAILY_URGENT_HOURS, MS_PER_HOUR,
};

/// §9.13: how often, in minutes, the daily sweep ends the games whose move ran out, lapses old challenges
/// and seeks and sends the emails and pushes due, while the server is awake. The Worker's hourly cron
/// (`apps/edge`'s `DAILY_SWEEP_CRON`) wakes it for one once one has something due (R4691000,
/// `DAILY_NEXT_PATH`).
pub const DAILY_SWEEP_MINUTES: u64 = 60;
/// §9.13: the route the Worker's cron posts the sweep to; outside `/api`, so the Worker's public `fetch`
/// never forwards it.
pub const DAILY_SWEEP_PATH: &str = "/daily-sweep";
/// R4691002: how long a shipped patch's catalog (`GET /api/catalog/:version`, R388) may be kept by a
/// browser and the Worker's edge cache, which then answers a repeat read without the server. A shipped
/// version never reopens, but a rename once touched them all; a day bounds what one leaves stale unpurged.
pub const CATALOG_SNAPSHOT_MAX_AGE_SECONDS: i64 = 86_400;
/// R4691000: the route the Worker asks, as the server goes to sleep, when a sweep next has something due
/// (`daily::notify::next_due`); outside `/api`, as the sweep's is.
pub const DAILY_NEXT_PATH: &str = "/daily-next";
/// §9.13: how many times a request ends a game on time when another request moved first and its log row
/// clashed (R3727000), before it answers what it read.
pub const DAILY_SETTLE_ATTEMPTS: usize = 3;
/// §9.13, R5440000: how many times a pairing seek reads the oldest waiting seek and tries to claim it with
/// its game, when another request took it first, before it opens its own.
pub const DAILY_SEEK_PAIR_ATTEMPTS: usize = 3;
/// §9.13: Resend's send endpoint for the "your move" emails (`daily::notify`), under the player mail's own
/// key (`PLAYER_RESEND_API_KEY`), never the operators' alert key.
pub const PLAYER_EMAIL_API_URL: &str = "https://api.resend.com/emails";
/// §9.13: who a "your move" email is from, on the domain Resend sends jackioh.com's mail for.
pub const PLAYER_EMAIL_FROM: &str = "JackiOh <no-reply@jackioh.com>";
/// §9.13: how long, in ms, a send to Resend may take before it is given up; the next sweep tries again,
/// as nothing was marked sent.
pub const PLAYER_EMAIL_TIMEOUT_MS: u64 = 10_000;
/// §9.13: the most "your move" emails the server sends in one UTC day, across every account, the sweep's
/// and the after-move queue's together, counted in the store (migration 0092's `daily_email_days`) so a
/// restart starts none afresh. Half of Resend's free plan's 100 a day, leaving the rest to the sign-in,
/// password-reset and alert mail of the same account. Past it no email goes that day; push still does. An
/// `i32`, as the column is.
pub const DAILY_PLAYER_EMAILS_PER_DAY: i32 = 50;
/// §9.13: how many profiles wait for the notifier's task (`daily::notify::NotifyQueue`) before a new one
/// is dropped; the next sweep decides for it, as nothing unsent is marked sent.
pub const DAILY_NOTIFY_QUEUE: usize = 256;
/// RFC 8030's `TTL`: how long, in seconds, a push service keeps a "your move" push for an offline device
/// (a day: the next one says it again).
pub const PUSH_TTL_SECONDS: u64 = 86_400;
/// How long a send to a push service may take, in milliseconds.
pub const PUSH_TIMEOUT_MS: u64 = 10_000;
/// RFC 8292's `sub`: how a push service reaches the site's operators about its pushes.
pub const VAPID_SUBJECT: &str = "mailto:no-reply@jackioh.com";
/// RFC 8292: how long one VAPID token is good for, in seconds (12 hours; the RFC caps it at 24).
pub const VAPID_TOKEN_SECONDS: i64 = 43_200;
/// §9.8: the most devices one account keeps push subscriptions for; a new one past it replaces the oldest.
pub const PUSH_MAX_DEVICES: usize = 10;
/// §9.8: the longest push endpoint or key the server keeps, in characters (an endpoint is a few hundred).
pub const PUSH_FIELD_MAX_LENGTH: usize = 2048;
/// §9.8, §9.13: the browsers' push services, the only hosts (or their subdomains, over https on the
/// default port) a subscription's endpoint may name, so the server's pushes reach nothing else: Firebase
/// Cloud Messaging under both its names (Chromium browsers but Edge), Mozilla's (Firefox), Apple's
/// (Safari) and Windows Push Notification Services (Edge).
pub const PUSH_SERVICE_HOSTS: [&str; 5] = [
    "fcm.googleapis.com",
    "android.googleapis.com",
    "push.services.mozilla.com",
    "push.apple.com",
    "notify.windows.com",
];
