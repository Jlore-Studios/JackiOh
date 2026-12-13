//! `jackioh-wasm`: the bindings the web client loads (docs/v0.3.0/SURFACE.md §10.1). JSON strings in and
//! out: the state is the `GameState` JSON object, which the client keeps behind its opaque `EngineState`
//! brand (CLAUDE.md rule 7) and hands back on every call. `apps/web/src/wasm/index.ts` is the only caller.
//!
//! Errors: a JSON argument that does not parse, or a setup the engine refuses, returns `Err(JsError)`
//! (SURFACE §10.1). `reduce` never throws on an illegal action: its refusal is the `error` of the
//! `ReduceResult` (SURFACE §6.1). A panic is a broken engine invariant (SURFACE §4.4.9);
//! `console_error_panic_hook` prints it before the trap.
//!
//! Every body, the JSON helpers and the state cache live in `jackioh-wasm-core` (#1505); this module keeps
//! the wasm-bindgen wrappers, the panic hook and the clock. The pure crates read none (CLAUDE.md rule 4, SURFACE §3): `ai_decide` hands the body
//! `js_sys::Date::now` against the deadline the page computed.
//!
//! The `jackioh-shared` calls keep its host contract (`crates/shared/README.md`). For `series`, `loadout`,
//! `host`, `ranked`, `bots` and `economy` the host holds the rows and records, hands them in on every call
//! (with the time, where the call needs it) and stores what comes back. `face` and `game_log` read the
//! catalog `init` registered and take the locale as an argument.

use jackioh_wasm_core as wasm_core;
use wasm_bindgen::prelude::*;

fn js<T>(answer: Result<T, String>) -> Result<T, JsError> {
    answer.map_err(|message| JsError::new(&message))
}

// Boot and the catalog

/// Once, before any other binding: panics print on the console and the catalog and card scripts are
/// registered (`jackioh_cards::register_all`, idempotent).
#[wasm_bindgen]
pub fn init() {
    console_error_panic_hook::set_once();
    jackioh_cards::register_all();
}

#[wasm_bindgen]
pub fn catalog() -> Result<String, JsError> {
    js(wasm_core::catalog())
}

/// The catalog version compiled in (SURFACE §11.3).
#[wasm_bindgen]
pub fn catalog_version() -> String {
    wasm_core::catalog_version()
}

/// R767000: the shipped versions carried for replays, oldest first.
#[wasm_bindgen]
pub fn carried_versions() -> Result<String, JsError> {
    js(wasm_core::carried_versions())
}

// The dungeon run (docs/dungeon-run.md DR14 part C)

// A run-rule refusal is a returned value (`{ "error": … }`, or `run_check_setup`'s nullable reason), never
// thrown: only unparsable JSON, or a setup TypeScript refused, is one.

#[wasm_bindgen]
pub fn run_content() -> Result<String, JsError> {
    js(wasm_core::run_content())
}

/// R3496000: `RunContent` for a catalog version: the build's own, a carried version's, or `null`.
#[wasm_bindgen]
pub fn run_content_at(version_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_content_at(version_json))
}

#[wasm_bindgen]
pub fn run_check_setup(setup_json: &str, unlocks_json: &str, content_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_check_setup(setup_json, unlocks_json, content_json))
}

/// R5737000: how the starting deck fills the level's slots, each slot's count from the lowest.
#[wasm_bindgen]
pub fn run_slot_fill(starter_json: &str, level_json: &str, content_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_slot_fill(starter_json, level_json, content_json))
}

#[wasm_bindgen]
pub fn run_create(setup_json: &str, unlocks_json: &str, content_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_create(setup_json, unlocks_json, content_json))
}

#[wasm_bindgen]
pub fn run_reduce(state_json: &str, content_json: &str, action_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_reduce(state_json, content_json, action_json))
}

#[wasm_bindgen]
pub fn run_fold(file_json: &str, content_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_fold(file_json, content_json))
}

#[wasm_bindgen]
pub fn run_fight_setup(state_json: &str, content_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_fight_setup(state_json, content_json))
}

#[wasm_bindgen]
pub fn run_fight_report(game_json: &str, human_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_fight_report(game_json, human_json))
}

#[wasm_bindgen]
pub fn run_score(state_json: &str, content_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_score(state_json, content_json))
}

#[wasm_bindgen]
pub fn run_embers(score_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_embers(score_json))
}

#[wasm_bindgen]
pub fn run_max_hp(state_json: &str, content_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_max_hp(state_json, content_json))
}

#[wasm_bindgen]
pub fn run_shop_prices(state_json: &str, content_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_shop_prices(state_json, content_json))
}

#[wasm_bindgen]
pub fn run_level_cost(level_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_level_cost(level_json))
}

#[wasm_bindgen]
pub fn run_constants() -> Result<String, JsError> {
    js(wasm_core::run_constants())
}

#[wasm_bindgen]
pub fn run_seed(source_json: &str) -> Result<String, JsError> {
    js(wasm_core::run_seed(source_json))
}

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

#[wasm_bindgen]
pub fn assault_catalog_content(catalog_json: &str) -> Result<String, JsError> {
    js(wasm_core::assault_catalog_content(catalog_json))
}

#[wasm_bindgen]
pub fn assault_placeholder_content(catalog_json: &str) -> Result<String, JsError> {
    js(wasm_core::assault_placeholder_content(catalog_json))
}

/// R4597000: the Assault's content for the browser, since the release.
#[wasm_bindgen]
pub fn assault_content() -> Result<String, JsError> {
    js(wasm_core::assault_content())
}

#[wasm_bindgen]
pub fn assault_content_at(version_json: &str) -> Result<String, JsError> {
    js(wasm_core::assault_content_at(version_json))
}

#[wasm_bindgen]
pub fn assault_day(date_json: &str, content_json: &str) -> Result<String, JsError> {
    js(wasm_core::assault_day(date_json, content_json))
}

#[wasm_bindgen]
pub fn assault_create(setup_json: &str, record_json: &str, day_json: &str) -> Result<String, JsError> {
    js(wasm_core::assault_create(setup_json, record_json, day_json))
}

#[wasm_bindgen]
pub fn assault_reduce(state_json: &str, day_json: &str, action_json: &str) -> Result<String, JsError> {
    js(wasm_core::assault_reduce(state_json, day_json, action_json))
}

#[wasm_bindgen]
pub fn assault_fight_setup(state_json: &str, day_json: &str) -> Result<String, JsError> {
    js(wasm_core::assault_fight_setup(state_json, day_json))
}

#[wasm_bindgen]
pub fn assault_fight_report(game_json: &str, human_json: &str) -> Result<String, JsError> {
    js(wasm_core::assault_fight_report(game_json, human_json))
}

#[wasm_bindgen]
pub fn assault_record(record_json: &str, state_json: &str) -> Result<String, JsError> {
    js(wasm_core::assault_record(record_json, state_json))
}

#[wasm_bindgen]
pub fn assault_fold(file_json: &str, day_json: &str) -> Result<String, JsError> {
    js(wasm_core::assault_fold(file_json, day_json))
}

#[wasm_bindgen]
pub fn assault_constants() -> Result<String, JsError> {
    js(wasm_core::assault_constants())
}

/// The day's Assault deck: a fresh random deck for a human (R258's draw), no lean (IA5).
#[wasm_bindgen]
pub fn assault_day_deck(date_json: &str) -> Result<String, JsError> {
    js(wasm_core::assault_day_deck(date_json))
}

// The engine (SURFACE §6.1)

#[wasm_bindgen]
pub fn create_game(args_json: &str) -> Result<String, JsError> {
    js(wasm_core::create_game(args_json))
}

#[wasm_bindgen]
pub fn begin_game(state_json: &str) -> Result<String, JsError> {
    js(wasm_core::begin_game(state_json))
}

#[wasm_bindgen]
pub fn reduce(state_json: &str, action_json: &str) -> Result<String, JsError> {
    js(wasm_core::reduce(state_json, action_json))
}

#[wasm_bindgen]
pub fn legal_actions(state_json: &str, player_id: &str) -> Result<String, JsError> {
    js(wasm_core::legal_actions(state_json, player_id))
}

#[wasm_bindgen]
pub fn view_for(state_json: &str, player_id: &str) -> Result<String, JsError> {
    js(wasm_core::view_for(state_json, player_id))
}

#[wasm_bindgen]
pub fn seat_to_act(state_json: &str) -> Result<String, JsError> {
    js(wasm_core::seat_to_act(state_json))
}

/// SURFACE §5.2's hash, eight lower-case hex digits.
#[wasm_bindgen]
pub fn hash_state(state_json: &str) -> Result<String, JsError> {
    js(wasm_core::hash_state(state_json))
}

#[wasm_bindgen]
pub fn fold(args_json: &str) -> Result<String, JsError> {
    js(wasm_core::fold(args_json))
}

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

/// The seat the player who began in `home` plays now (R677).
#[wasm_bindgen]
pub fn seat_played_by(state_json: &str, home: &str) -> Result<String, JsError> {
    js(wasm_core::seat_played_by(state_json, home))
}

#[wasm_bindgen]
pub fn find_instance(state_json: &str, instance_id: &str) -> Result<String, JsError> {
    js(wasm_core::find_instance(state_json, instance_id))
}

/// R3100000: `CombatForecast`, what each attack `seat` may declare would do.
#[wasm_bindgen]
pub fn combat_forecast(state_json: &str, seat: &str) -> Result<String, JsError> {
    js(wasm_core::combat_forecast(state_json, seat))
}

/// `EmoteId[]`: emote hand `seat` is dealt for `seed` (R1341), matching the match actor (R1342).
#[wasm_bindgen]
pub fn deal_emote_hand(seed: &str, seat: &str) -> Result<String, JsError> {
    js(wasm_core::deal_emote_hand(seed, seat))
}

/// R1420's preview, in the browser: from this call on, for the module's life, `sets` (`SetName[]`) count as
/// sets that ship. Only a module built with the `preview` feature can (`scripts/build-wasm.sh` builds it for
/// development, the unit tests and the e2e client; apps/web's `prebuild` builds production without it); any
/// other refuses a set. The hotseat route calls it for its E2E `preview` in development only (#552).
#[wasm_bindgen]
pub fn preview_sets(sets_json: &str) -> Result<(), JsError> {
    js(wasm_core::preview_sets(sets_json))
}

// Duos co-op (#936 SPEC S4, S8): the wrappers over two duels, for `/dev/duos`'s four-seat hotseat.
// The bodies live in core behind its `duos` feature, which this crate's `duos` feature reaches.

#[wasm_bindgen]
pub fn duos_create(options_json: &str) -> Result<String, JsError> {
    js(wasm_core::duos_create(options_json))
}

#[wasm_bindgen]
pub fn duos_begin(state_json: &str) -> Result<String, JsError> {
    js(wasm_core::duos_begin(state_json))
}

#[wasm_bindgen]
pub fn duos_reduce(state_json: &str, action_json: &str) -> Result<String, JsError> {
    js(wasm_core::duos_reduce(state_json, action_json))
}

#[wasm_bindgen]
pub fn duos_legal_actions(state_json: &str, seat: &str) -> Result<String, JsError> {
    js(wasm_core::duos_legal_actions(state_json, seat))
}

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
/// `(rngSeed, rngCursor)`. Once the clock passes `deadline_ms` (a `Date.now()` time) the search answers with
/// its best so far; `deadline_ms <= 0` means no clock: the decision depends only on `(state, seed, cursor,
/// budget)`.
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

/// R2102000: whether `seat` has a sure win this turn by what it can see; `deadline_ms <= 0` is no clock.
#[wasm_bindgen]
pub fn lethal_hint(state_json: &str, seat: &str, deadline_ms: f64) -> Result<bool, JsError> {
    js(wasm_core::lethal_hint(
        state_json,
        seat,
        deadline_ms,
        js_sys::Date::now,
    ))
}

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
/// `AI_GATE_BUDGET`, `SHADOW_BAN_IDS`, `FIXTURE_BANNED_IDS`, `FIXTURE_GATED_SETS` and `AI_DECK` for practice,
/// the tutorial harness and the lean toggle (`AI_DECK.leanMinShare`, R1370); `RUN`, the dungeon run's
/// numbers; and each constant of `apps/web/src/wire/engineConfig.ts` by name, so a host restates none
/// (CLAUDE.md rule 9). `FIXTURE_BANNED_IDS` is the frozen fixture pool (#1113), `SHADOW_BAN_IDS` as it
/// stood when the fixtures were dealt, and `FIXTURE_GATED_SETS` the sets it never deals from (R5678004).
#[wasm_bindgen]
pub fn constants() -> Result<String, JsError> {
    js(wasm_core::constants())
}

/// R6823000: a card's AI competence for the card statistics (SPEC §9.11), `jackioh_ai::ai_competence`:
/// `{ percent, level, levelPenalty, sweep, sweepPenalty }`, or `null` for a definition with no figure.
#[wasm_bindgen]
pub fn ai_competence(card_id: &str) -> Result<String, JsError> {
    js(wasm_core::ai_competence(card_id))
}

// The engine's tables the web's tests read (`subsystems.*`)

/// ME-CRAFT (Meditative #17, R880): the engine's verdict on a recipe at the chosen cost, so the block editor
/// shows what the reducer will say and the client decides nothing (CLAUDE.md rule 7). `prompt_json` is the
/// open prompt's `{ craftMode, craftOffer }` (R1563007).
#[wasm_bindgen]
pub fn craft_preview(recipe_json: &str, cost: f64, prompt_json: &str) -> Result<String, JsError> {
    js(wasm_core::craft_preview(recipe_json, cost, prompt_json))
}

#[wasm_bindgen]
pub fn engine_tables() -> Result<String, JsError> {
    js(wasm_core::engine_tables())
}

// The validator (SPEC §9.4: one module, client and server)

/// One validator call by its TypeScript name, its argument and result as JSON (SURFACE §10.1).
#[wasm_bindgen]
pub fn validator(call: &str, input_json: &str) -> Result<String, JsError> {
    js(wasm_core::validator(call, input_json))
}

// The Conquest series rules (SPEC §9.5, #3098: `jackioh-shared`, which the server calls natively)

/// One call of the Conquest series rules: a `SeriesCall` as JSON in, a `SeriesAnswer` as JSON out.
#[wasm_bindgen]
pub fn series(call_json: &str) -> Result<String, JsError> {
    js(wasm_core::series(call_json))
}

// The loadout visibility rule (SPEC §10.8, #3102: `jackioh-shared`, which the server calls natively)

/// One call of the loadout visibility rule: a `LoadoutCall` as JSON in, a `LoadoutAnswer` as JSON out.
#[wasm_bindgen]
pub fn loadout(call_json: &str) -> Result<String, JsError> {
    js(wasm_core::loadout(call_json))
}

// What a card face prints (#3106: `jackioh-shared`'s face model, in the reader's words)

/// One call of the face model: a `FaceCall` as JSON in, a `FaceAnswer` as JSON out.
#[wasm_bindgen]
pub fn face(call_json: &str) -> Result<String, JsError> {
    js(wasm_core::face(call_json))
}

// The game log's lines (#3108: `jackioh-shared`'s log, in the reader's words)

/// One call of the game log: a `LogCall` as JSON in, a `LogAnswer` as JSON out.
#[wasm_bindgen]
pub fn game_log(call_json: &str) -> Result<String, JsError> {
    js(wasm_core::log(call_json))
}

// The match host's machine (SPEC §9.5, #3101: `jackioh-shared`, which the server calls natively)

/// One call of the match host's machine: a `HostCall` as JSON in, a `HostAnswer` as JSON out.
#[wasm_bindgen]
pub fn host(call_json: &str) -> Result<String, JsError> {
    js(wasm_core::host(call_json))
}

// The ranked ladder (SPEC §9.12, #3105: `jackioh-shared`, which the server calls natively)

/// One call of the ranked ladder's rules: a `RankedCall` as JSON in, a `RankedAnswer` as JSON out.
#[wasm_bindgen]
pub fn ranked(call_json: &str) -> Result<String, JsError> {
    js(wasm_core::ranked(call_json))
}

// The ladder bots (SPEC §9.12, #3103: `jackioh-shared`, which the server calls natively)

/// One call of the decisions around a ladder bot: a `BotCall` as JSON in, a `BotAnswer` as JSON out.
#[wasm_bindgen]
pub fn bots(call_json: &str) -> Result<String, JsError> {
    js(wasm_core::bots(call_json))
}

/// The move a ladder bot owes: a `DecideCall` in, the `BotChoice` to feed back out. Past `deadline_ms` (a
/// `Date.now()` time) the search answers with its best so far; `deadline_ms <= 0` means no clock.
#[wasm_bindgen]
pub fn bot_decide(call_json: &str, deadline_ms: f64) -> Result<String, JsError> {
    js(wasm_core::bot_decide(call_json, deadline_ms, js_sys::Date::now))
}

// The collection economy's decisions (SPEC §14, #3104: `jackioh-shared`, which the server calls natively)

/// One call of the economy's decisions: an `EconomyCall` as JSON in, an `EconomyAnswer` as JSON out.
#[wasm_bindgen]
pub fn economy(call_json: &str) -> Result<String, JsError> {
    js(wasm_core::economy(call_json))
}
