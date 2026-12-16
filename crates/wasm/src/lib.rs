//! `jackioh-wasm`: the bindings the web client loads (docs/v0.3.0/SURFACE.md §10.1). JSON strings in
//! and out, nothing else crosses: the state is the `GameState` JSON object, which the client keeps
//! behind its opaque `EngineState` brand (CLAUDE.md rule 7) and hands back on every call.
//!
//! `apps/web/src/wasm/index.ts` is the only caller: the hotseat port, the practice worker and the
//! `@jackioh/*` aliases (`apps/web/src/wire/`) reach the engine, the AI and the validator through it.
//!
//! Errors: a JSON argument that does not parse, or a setup the engine refuses, returns `Err(JsError)`
//! (SURFACE §10.1). `reduce` never throws on an illegal action: its refusal is the `error` of the
//! `ReduceResult` (SURFACE §6.1). A panic is an engine invariant broken (SURFACE §4.4.9);
//! `console_error_panic_hook` prints it on the console before the trap.
//!
//! Every body, the JSON helpers and the state cache live in `jackioh-wasm-core` (#1505), which the C
//! module (`crates/wasm/c`, #3093) wraps too; this module keeps the wasm-bindgen wrappers, the panic
//! hook and the clock. The pure crates never read a clock (CLAUDE.md rule 4, SURFACE §3): `ai_decide`
//! hands the body `js_sys::Date::now` against the deadline the page computed.

use jackioh_wasm_core as wasm_core;
use wasm_bindgen::prelude::*;

/// One body's answer as JavaScript sees it: the value, or an `Error` thrown with the body's message.
fn js<T>(answer: Result<T, String>) -> Result<T, JsError> {
    answer.map_err(|message| JsError::new(&message))
}

// Boot and the catalog

/// Once, before any other binding: panics print on the console, and the catalog and the card scripts
/// are registered with the engine (`jackioh_cards::register_all`, idempotent).
#[wasm_bindgen]
pub fn init() {
    console_error_panic_hook::set_once();
    jackioh_cards::register_all();
}

/// The registered catalog, `CardDefs`.
#[wasm_bindgen]
pub fn catalog() -> Result<String, JsError> {
    js(wasm_core::catalog())
}

/// The catalog version compiled in from `crates/cards/patches/patches.json` (SURFACE §11.3).
#[wasm_bindgen]
pub fn catalog_version() -> String {
    wasm_core::catalog_version()
}

/// R767000: the shipped versions this module carries for replays, oldest first: in the browser, those
/// from `crates/cards/build.rs`'s `BROWSER_CARRIED_FROM` on.
#[wasm_bindgen]
pub fn carried_versions() -> Result<String, JsError> {
    js(wasm_core::carried_versions())
}

// The dungeon run (docs/dungeon-run.md DR14 part C)

// A run-rule refusal is a returned value (`{ "error": … }`, or `run_check_setup`'s nullable
// reason), never thrown: only JSON that does not parse, or a setup TypeScript refused, is one.

/// `RunContent`: `run_catalog_content` over the compiled-in catalog.
#[wasm_bindgen]
pub fn run_content() -> Result<String, JsError> {
    js(wasm_core::run_content())
}

/// R3496000: `RunContent` for a catalog version: the build's own, a carried version's, or `null`.
#[wasm_bindgen]
pub fn run_content_at(version_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_content_at(version_json))
}

/// R6063507: the Sovereigns' `RunContent` for a catalog version, or `null`.
#[wasm_bindgen]
pub fn run_sovereigns_content_at(version_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_sovereigns_content_at(version_json))
}

/// `null` when the setup may start a run, else the reason.
#[wasm_bindgen]
pub fn run_check_setup(setup_json: &str, unlocks_json: &str, content_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_check_setup(setup_json, unlocks_json, content_json))
}

/// R5737000: how the starting deck fills the level's slots, each slot's count from the lowest.
#[wasm_bindgen]
pub fn run_slot_fill(starter_json: &str, level_json: &str, content_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_slot_fill(starter_json, level_json, content_json))
}

/// `{ state }` for a run started, `{ error }` for a setup the run refuses.
#[wasm_bindgen]
pub fn run_create(setup_json: &str, unlocks_json: &str, content_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_create(setup_json, unlocks_json, content_json))
}

/// `{ state }` for the run after one action, `{ error }` for an action the run refuses.
#[wasm_bindgen]
pub fn run_reduce(state_json: &str, content_json: &str, action_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_reduce(state_json, content_json, action_json))
}

/// `{ state }` for a run file folded, `{ error }` naming the first refused step.
#[wasm_bindgen]
pub fn run_fold(file_json: &str, content_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_fold(file_json, content_json))
}

/// The fight being played, or `null` outside one.
#[wasm_bindgen]
pub fn run_fight_setup(state_json: &str, content_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_fight_setup(state_json, content_json))
}

/// `{ action }` for the `FightOver` a finished fight sends, `{ error }` for a game that reports none.
#[wasm_bindgen]
pub fn run_fight_report(game_json: &str, human_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_fight_report(game_json, human_json))
}

/// The run's score so far.
#[wasm_bindgen]
pub fn run_score(state_json: &str, content_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_score(state_json, content_json))
}

/// The Embers a score pays.
#[wasm_bindgen]
pub fn run_embers(score_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_embers(score_json))
}

/// The run's max HP, before no fight and after every artifact and blessing.
#[wasm_bindgen]
pub fn run_max_hp(state_json: &str, content_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_max_hp(state_json, content_json))
}

/// What a shop's services cost this run: the Coin prices after the discount, the Ticket prices and
/// each relic's next level.
#[wasm_bindgen]
pub fn run_shop_prices(state_json: &str, content_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_shop_prices(state_json, content_json))
}

/// The Embers that raise the starting deck from `level` to the next, or `null` at the ladder's top.
#[wasm_bindgen]
pub fn run_level_cost(level_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_level_cost(level_json))
}

/// The run's numbers the screens show, so the client states none (CLAUDE.md rule 9).
#[wasm_bindgen]
pub fn run_constants() -> Result<String, JsError> {
    js(wasm_core::run_constants())
}

/// A seed of `RUN_SEED_LENGTH` capital letters drawn from any text.
#[wasm_bindgen]
pub fn run_seed(source_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_seed(source_json))
}

/// The daily run's seed: the date's and the day's run number.
#[wasm_bindgen]
pub fn run_daily_seed(date_json: &str, n_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_daily_seed(date_json, n_json))
}

// The Infinite Assault (docs/infinite-assault.md IA1, IA5, IA9)

/// "2026-11-23" -> "assault-2026-11-23", or refused.
#[wasm_bindgen]
pub fn assault_day_seed(date_json: &str) -> Result<String, JsError> {
    js(wasm_core::assault_day_seed(date_json))
}

/// The set's cards by tag + assault.json.
#[wasm_bindgen]
pub fn assault_catalog_content(catalog_json: &str) -> Result<String, JsError> {
    js(wasm_core::assault_catalog_content(catalog_json))
}

/// Shipped stand-ins until the release.
#[wasm_bindgen]
pub fn assault_placeholder_content(catalog_json: &str) -> Result<String, JsError> {
    js(wasm_core::assault_placeholder_content(catalog_json))
}

/// R4597000: the Assault's content for the browser: `assault_catalog_content`, since the release.
#[wasm_bindgen]
pub fn assault_content() -> Result<String, JsError> {
    js(wasm_core::assault_content())
}

/// R3496000: `AssaultContent` for a catalog version: the build's own, a carried version's, or `null`.
#[wasm_bindgen]
pub fn assault_content_at(version_json: &str) -> Result<String, JsError> {
    js(wasm_core::assault_content_at(version_json))
}

/// The day's deal: 20 levels and their escalations, or refused.
#[wasm_bindgen]
pub fn assault_day(date_json: &str, content_json: &str) -> Result<String, JsError> {
    js(wasm_core::assault_day(date_json, content_json))
}

/// `{ state }` for an attempt started, `{ error }` for a setup the attempt refuses.
#[wasm_bindgen]
pub fn assault_create(setup_json: &str, record_json: &str, day_json: &str) -> Result<String, JsError> {
    js(wasm_core::assault_create(setup_json, record_json, day_json))
}

/// `{ state }` after one action, `{ error }` for an action the attempt refuses.
#[wasm_bindgen]
pub fn assault_reduce(state_json: &str, day_json: &str, action_json: &str) -> Result<String, JsError> {
    js(wasm_core::assault_reduce(state_json, day_json, action_json))
}

/// The fight being played (`AssaultFightSetup`), or `null` outside one.
#[wasm_bindgen]
pub fn assault_fight_setup(state_json: &str, day_json: &str) -> Result<String, JsError> {
    js(wasm_core::assault_fight_setup(state_json, day_json))
}

/// `{ action }` for the `FightOver` a finished fight sends, `{ error }` for a game that reports none.
#[wasm_bindgen]
pub fn assault_fight_report(game_json: &str, human_json: &str) -> Result<String, JsError> {
    js(wasm_core::assault_fight_report(game_json, human_json))
}

/// The day's record folded with the attempt's progress.
#[wasm_bindgen]
pub fn assault_record(record_json: &str, state_json: &str) -> Result<String, JsError> {
    js(wasm_core::assault_record(record_json, state_json))
}

/// `{ state }` for an attempt file folded, `{ error }` naming the first refused step.
#[wasm_bindgen]
pub fn assault_fold(file_json: &str, day_json: &str) -> Result<String, JsError> {
    js(wasm_core::assault_fold(file_json, day_json))
}

/// The Assault's numbers the screens show, so the client states none (CLAUDE.md rule 9).
#[wasm_bindgen]
pub fn assault_constants() -> Result<String, JsError> {
    js(wasm_core::assault_constants())
}

/// The day's Assault deck: practice's fresh random deck for a human (R258's draw, `banned: []`),
/// seeded `{day seed}-deck`, no lean (IA5).
#[wasm_bindgen]
pub fn assault_day_deck(date_json: &str) -> Result<String, JsError> {
    js(wasm_core::assault_day_deck(date_json))
}

// The engine (SURFACE §6.1)

/// `GameState` from JSON arguments.
#[wasm_bindgen]
pub fn create_game(args_json: &str) -> Result<String, JsError> {
    js(wasm_core::create_game(args_json))
}

/// `ReduceResult`: `{ state, events, error? }`.
#[wasm_bindgen]
pub fn begin_game(state_json: &str) -> Result<String, JsError> {
    js(wasm_core::begin_game(state_json))
}

/// `ReduceResult`. An illegal action is refused in `error`, never thrown (SURFACE §6.1).
#[wasm_bindgen]
pub fn reduce(state_json: &str, action_json: &str) -> Result<String, JsError> {
    js(wasm_core::reduce(state_json, action_json))
}

/// `ActionBody[]`: everything `player` may legally do now.
#[wasm_bindgen]
pub fn legal_actions(state_json: &str, player_id: &str) -> Result<String, JsError> {
    js(wasm_core::legal_actions(state_json, player_id))
}

/// `PlayerView`: the only window the client has onto the game (SPEC §10.8).
#[wasm_bindgen]
pub fn view_for(state_json: &str, player_id: &str) -> Result<String, JsError> {
    js(wasm_core::view_for(state_json, player_id))
}

/// `"p1"`, `"p2"`, or `""` when no seat owes an action.
#[wasm_bindgen]
pub fn seat_to_act(state_json: &str) -> Result<String, JsError> {
    js(wasm_core::seat_to_act(state_json))
}

/// SURFACE §5.2's hash, eight lower-case hex digits.
#[wasm_bindgen]
pub fn hash_state(state_json: &str) -> Result<String, JsError> {
    js(wasm_core::hash_state(state_json))
}

/// `{ state, errors: [{ nonce, error }] }`. Setup is checked first; refused actions are collected.
#[wasm_bindgen]
pub fn fold(args_json: &str) -> Result<String, JsError> {
    js(wasm_core::fold(args_json))
}

/// R768: `ReplayOpen`. The setup is checked as `fold` checks it, under the catalog the game was played
/// on (R767000): this build's own or one it carries. A game of any other version is refused as
/// `earlier_patch` before its decks are read.
#[wasm_bindgen]
pub fn replay_open(args_json: &str, record_json: &str) -> Result<String, JsError> {
    js(wasm_core::replay_open(args_json, record_json))
}

/// R768: `ReplayPage`, `{ from, steps: [{ step, turn, view }], reduces }`.
#[wasm_bindgen]
pub fn replay_page(checkpoints_json: &str, seat: &str, from: u32, count: u32) -> Result<String, JsError> {
    js(wasm_core::replay_page(checkpoints_json, seat, from, count))
}

/// `LastBoardEntry[]`: the board `seat` takes away (R417, R508).
#[wasm_bindgen]
pub fn last_board_for(state_json: &str, seat: &str) -> Result<String, JsError> {
    js(wasm_core::last_board_for(state_json, seat))
}

/// `"p1"` or `"p2"`: the seat the player who began in `home` plays now (R677).
#[wasm_bindgen]
pub fn seat_played_by(state_json: &str, home: &str) -> Result<String, JsError> {
    js(wasm_core::seat_played_by(state_json, home))
}

/// `CardInstance` JSON, or `"null"` when no card has that id.
#[wasm_bindgen]
pub fn find_instance(state_json: &str, instance_id: &str) -> Result<String, JsError> {
    js(wasm_core::find_instance(state_json, instance_id))
}

/// R3100000: `CombatForecast`, `{ attacks: AttackForecast[], lethal }`: what each attack `seat` may declare
/// would do, as the board shows it, for the tutorial's coach (`engine::combat_forecast`).
#[wasm_bindgen]
pub fn combat_forecast(state_json: &str, seat: &str) -> Result<String, JsError> {
    js(wasm_core::combat_forecast(state_json, seat))
}

/// `EmoteId[]`: emote hand `seat` is dealt for `seed` (R1341), matching the match actor (R1342).
#[wasm_bindgen]
pub fn deal_emote_hand(seed: &str, seat: &str) -> Result<String, JsError> {
    js(wasm_core::deal_emote_hand(seed, seat))
}

/// R1420's preview, in the browser: from this call on, for the module's life (WebAssembly runs one
/// thread), `sets` (`SetName[]`) count as sets that ship. Only a module built with the `preview` feature
/// can preview (`scripts/build-wasm.sh` builds it for development, the unit tests and the e2e client;
/// apps/web's `prebuild` builds the production bundle without it); any other refuses a set. The hotseat
/// route calls it for its E2E injection's `preview` in development builds only (#552).
#[wasm_bindgen]
pub fn preview_sets(sets_json: &str) -> Result<(), JsError> {
    js(wasm_core::preview_sets(sets_json))
}

// Duos co-op (#936 SPEC S4, S8): the wrappers over two duels, for `/dev/duos`'s four-seat hotseat.
// The bodies live in core behind its `duos` feature, which this crate's `duos` feature reaches.

/// `DuosState` from options JSON.
#[wasm_bindgen]
pub fn duos_create(options_json: &str) -> Result<String, JsError> {
    js(wasm_core::duos_create(options_json))
}

/// `{ state, events, error? }`: both duels set up, all four mulligans open (B1, B2).
#[wasm_bindgen]
pub fn duos_begin(state_json: &str) -> Result<String, JsError> {
    js(wasm_core::duos_begin(state_json))
}

/// `{ state, events, error? }` for one `DuosAction`; an illegal one is refused in `error`, never thrown.
#[wasm_bindgen]
pub fn duos_reduce(state_json: &str, action_json: &str) -> Result<String, JsError> {
    js(wasm_core::duos_reduce(state_json, action_json))
}

/// `DuosActionBody[]`: everything `seat` may do now.
#[wasm_bindgen]
pub fn duos_legal_actions(state_json: &str, seat: &str) -> Result<String, JsError> {
    js(wasm_core::duos_legal_actions(state_json, seat))
}

/// `DuosView`: the only window the client has onto a Duos game (B23).
#[wasm_bindgen]
pub fn duos_view_for(state_json: &str, seat: &str) -> Result<String, JsError> {
    js(wasm_core::duos_view_for(state_json, seat))
}

// The AI (SURFACE §9)

/// Whether `seat` owes an action the AI should take now (R187, R188).
#[wasm_bindgen]
pub fn ai_to_act(state_json: &str, seat: &str) -> Result<bool, JsError> {
    js(wasm_core::ai_to_act(state_json, seat))
}

/// `{ decision: Decision | null, rngCursor }`. The AI draws only from its own stream, rebuilt from
/// `(rngSeed, rngCursor)`; the cursor it stopped at comes back so the caller resumes it there. Once the
/// clock passes `deadline_ms` (a `Date.now()` time) the search answers with its best so far;
/// `deadline_ms <= 0` means no clock, so the decision depends only on `(state, seed, cursor, budget)`.
#[wasm_bindgen]
pub fn ai_decide(
    state_json: &str,
    seat: &str,
    options_json: &str,
    deadline_ms: f64,
) -> Result<String, JsError> {
    js(wasm_core::ai_decide(
        state_json,
        seat,
        options_json,
        deadline_ms,
        js_sys::Date::now,
    ))
}

/// R2102000: whether `seat` has a sure win this turn by what it can see, the practice AI's lethal hint.
/// A search still running once the clock passes `deadline_ms` (as `ai_decide`'s) lights nothing;
/// `deadline_ms <= 0` means no clock.
#[wasm_bindgen]
pub fn lethal_hint(state_json: &str, seat: &str, deadline_ms: f64) -> Result<bool, JsError> {
    js(wasm_core::lethal_hint(
        state_json,
        seat,
        deadline_ms,
        js_sys::Date::now,
    ))
}

/// `{ deck, rngCursor }`. Every key but `rngSeed`, `rngCursor` and `size` is `AiDeckOptions`' own, read
/// by its own serde, so an absent `banned` (the shadow ban), an absent `theme` (roll one) and a `null`
/// one (none) keep their meanings, and so does an absent `leanSet` (no lean, R1370).
#[wasm_bindgen]
pub fn build_ai_deck(options_json: &str) -> Result<String, JsError> {
    js(wasm_core::build_ai_deck(options_json))
}

/// `{ action: ActionBody | null, rngCursor }`: §10.7's random policy drawing from `(rng_seed, rng_cursor)`.
#[wasm_bindgen]
pub fn choose_action(
    state_json: &str,
    seat: &str,
    rng_seed: &str,
    rng_cursor: f64,
) -> Result<String, JsError> {
    js(wasm_core::choose_action(state_json, seat, rng_seed, rng_cursor))
}

/// Every rules, AI and run number a client reads, as one flat JSON object (#3093): `AI_BUDGET`,
/// `AI_GATE_BUDGET`, `SHADOW_BAN_IDS`, `FIXTURE_BANNED_IDS` and `AI_DECK` for practice, the tutorial
/// harness, the "More cards from the newest set" toggle (`AI_DECK.leanMinShare`, R1370) and their tests;
/// `RUN`, the dungeon run's numbers (`run_constants`'s object); and each constant of
/// `apps/web/src/wire/engineConfig.ts` by its own name (`DECK_SIZE`, …), so a host restates none
/// (CLAUDE.md rule 9). `FIXTURE_BANNED_IDS` is the frozen fixture pool (issue #1113), `SHADOW_BAN_IDS` as
/// it stood when the fixtures were dealt.
#[wasm_bindgen]
pub fn constants() -> Result<String, JsError> {
    js(wasm_core::constants())
}

// The engine's tables the web's tests read (`subsystems.*`)

/// ME-CRAFT (Meditative #17, R880): the engine's own verdict on a recipe at the chosen cost, so the
/// block editor shows what the reducer will say and the client decides nothing (CLAUDE.md rule 7).
/// `prompt_json` is the open prompt's `{ craftMode, craftOffer }` (R1563007).
#[wasm_bindgen]
pub fn craft_preview(recipe_json: &str, cost: f64, prompt_json: &str) -> Result<String, JsError> {
    js(wasm_core::craft_preview(recipe_json, cost, prompt_json))
}

/// `{ chaosEffects: [{label}], chaosPlusEffects: [{label}], chaosMedEffects: [{label}], heroPowerNames,
/// heroPowers: [{name, x, title, radiantTitle, label, radiantLabel}] }`.
#[wasm_bindgen]
pub fn engine_tables() -> Result<String, JsError> {
    js(wasm_core::engine_tables())
}

// The validator (SPEC §9.4: one module, client and server)

/// One validator call by its TypeScript name; the input and the output are that function's argument
/// and result, as JSON (SURFACE §10.1). `checkDeckDraft` takes core's `DeckDraftRequest`.
#[wasm_bindgen]
pub fn validator(call: &str, input_json: &str) -> Result<String, JsError> {
    js(wasm_core::validator(call, input_json))
}

// The Conquest series rules (SPEC §9.5, #3098: `jackioh-shared`, which the server calls natively)

/// One call of the Conquest series rules: a `SeriesCall` as JSON in, a `SeriesAnswer` as JSON out. The
/// host holds the series row and hands it back on every call (`crates/shared/README.md`).
#[wasm_bindgen]
pub fn series(call_json: &str) -> Result<String, JsError> {
    js(wasm_core::series(call_json))
}

// The loadout visibility rule (SPEC §10.8, #3102: `jackioh-shared`, which the server calls natively)

/// One call of the loadout visibility rule: a `LoadoutCall` as JSON in, a `LoadoutAnswer` as JSON out. The
/// host holds the match's deal and each receiver's `sent` set and hands them back on every call
/// (`crates/shared/README.md`).
#[wasm_bindgen]
pub fn loadout(call_json: &str) -> Result<String, JsError> {
    js(wasm_core::loadout(call_json))
}

// What a card face prints (#3106: `jackioh-shared`'s face model, in the reader's words)

/// One call of the face model: a `FaceCall` as JSON in, a `FaceAnswer` as JSON out. The catalog is the one
/// `init` registered; the locale is an argument of the call (`crates/shared/README.md`).
#[wasm_bindgen]
pub fn face(call_json: &str) -> Result<String, JsError> {
    js(wasm_core::face(call_json))
}

// The game log's lines (#3108: `jackioh-shared`'s log, in the reader's words)

/// One call of the game log: a `LogCall` as JSON in, a `LogAnswer` as JSON out. The catalog is the one
/// `init` registered; the locale is an argument of the call (`crates/shared/README.md`).
#[wasm_bindgen]
pub fn game_log(call_json: &str) -> Result<String, JsError> {
    js(wasm_core::log(call_json))
}

// The match host's machine (SPEC §9.5, #3101: `jackioh-shared`, which the server calls natively)

/// One call of the match host's machine: a `HostCall` as JSON in, a `HostAnswer` as JSON out. The host
/// holds the `DuelHost` and hands it back on every call (`crates/shared/README.md`).
#[wasm_bindgen]
pub fn host(call_json: &str) -> Result<String, JsError> {
    js(wasm_core::host(call_json))
}

// The ranked ladder (SPEC §9.12, #3105: `jackioh-shared`, which the server calls natively)

/// One call of the ranked ladder's rules: a `RankedCall` as JSON in, a `RankedAnswer` as JSON out. The host
/// holds the ladder's records and passes the time in (`crates/shared/README.md`).
#[wasm_bindgen]
pub fn ranked(call_json: &str) -> Result<String, JsError> {
    js(wasm_core::ranked(call_json))
}

// The ladder bots (SPEC §9.12, #3103: `jackioh-shared`, which the server calls natively)

/// One call of the decisions around a ladder bot: a `BotCall` as JSON in, a `BotAnswer` as JSON out. The
/// host reads its store into plain records and writes what comes out (`crates/shared/README.md`).
#[wasm_bindgen]
pub fn bots(call_json: &str) -> Result<String, JsError> {
    js(wasm_core::bots(call_json))
}

/// The move a ladder bot owes: a `DecideCall` (the `DuelHost` and the `DecideRequest` the machine made) as
/// JSON in, the `BotChoice` to feed it back out. Once the clock passes `deadline_ms` (a `Date.now()` time)
/// the search answers with its best so far; `deadline_ms <= 0` means no clock.
#[wasm_bindgen]
pub fn bot_decide(call_json: &str, deadline_ms: f64) -> Result<String, JsError> {
    js(wasm_core::bot_decide(call_json, deadline_ms, js_sys::Date::now))
}

// The collection economy's decisions (SPEC §14, #3104: `jackioh-shared`, which the server calls natively)

/// One call of the economy's decisions: an `EconomyCall` as JSON in, an `EconomyAnswer` as JSON out. The host
/// reads the records from its store and writes the answer's grants back (`crates/shared/README.md`).
#[wasm_bindgen]
pub fn economy(call_json: &str) -> Result<String, JsError> {
    js(wasm_core::economy(call_json))
}
