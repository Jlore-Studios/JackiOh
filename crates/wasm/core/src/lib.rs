//! `jackioh-wasm-core`: the bodies `crates/wasm` binds. JSON strings in and out: the state is the
//! `GameState` JSON object, which the client keeps behind its opaque `EngineState` brand (CLAUDE.md rule 7)
//! and hands back on every call. `crates/wasm` wraps each body for wasm-bindgen.
//!
//! The state cache (`STATE_CACHE`): the bodies keep the few states they parsed or produced last, each under
//! its exact JSON text. A text that differs by one byte is parsed, so the answer never depends on the cache.
//!
//! Errors are `String`s, each module's own failure. The clock is the caller's (`ai_decide` takes `now_ms`),
//! so this crate reads none (CLAUDE.md rule 4, SURFACE §3).

use std::cell::RefCell;
use std::rc::Rc;
use std::str::FromStr;

use jackioh_engine::replay::ReplayInput;
use jackioh_engine::{
    self as engine, Action, CardDefs, CraftRecipe, CreateGameArgs, DECK_SIZE, FoldArgs, GameState, PlayerId,
    ReduceResult, ReplayCheckpoints, ReplayRecord, Rng, SetupKind,
};
use jackioh_run::{
    AssaultAction, AssaultContent, AssaultDay, AssaultFile, AssaultRecord, AssaultSetup, AssaultState,
    RunAction, RunContent, RunFile, RunSetup, RunState, RunUnlocks,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

mod constants;
pub use constants::constants;

// JSON in, JSON out

pub fn parse<T: DeserializeOwned>(what: &str, text: &str) -> Result<T, String> {
    serde_json::from_str(text).map_err(|error| format!("{what}: {error}"))
}

pub fn to_json<T: Serialize + ?Sized>(value: &T) -> Result<String, String> {
    serde_json::to_string(value).map_err(|error| format!("could not serialize the result: {error}"))
}

fn outcome<T: Serialize, E: Serialize>(key: &str, result: Result<T, E>) -> Result<String, String> {
    match result {
        Ok(value) => to_json(&json!({ key: value })),
        Err(refusal) => to_json(&json!({ "error": refusal })),
    }
}

pub fn player(text: &str) -> Result<PlayerId, String> {
    PlayerId::from_str(text).map_err(|error| error.to_string())
}

/// How many states the cache keeps: the one a call asks about, the one `reduce` returned
/// from it, and a second game's.
const STATE_CACHE: usize = 4;

thread_local! {
    /// Most recently used first. WebAssembly runs one thread, so `thread_local!` avoids a `static mut`.
    static STATES: RefCell<Vec<(String, Rc<GameState>)>> = const { RefCell::new(Vec::new()) };
}

fn cached_state(state_json: &str) -> Option<Rc<GameState>> {
    STATES.with(|states| {
        let mut states = states.borrow_mut();
        let at = states.iter().position(|(text, _)| same_text(text, state_json))?;
        let entry = states.remove(at);
        let state = Rc::clone(&entry.1);
        states.insert(0, entry);
        Some(state)
    })
}

/// `a == b`, eight bytes at a time: WebAssembly's `memcmp` goes byte by byte over the ~80 KB state.
fn same_text(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let (left, right) = (a.as_chunks::<8>(), b.as_chunks::<8>());
    left.0
        .iter()
        .zip(right.0.iter())
        .all(|(x, y)| u64::from_ne_bytes(*x) == u64::from_ne_bytes(*y))
        && left.1 == right.1
}

fn remember(text: String, state: Rc<GameState>) {
    STATES.with(|states| {
        let mut states = states.borrow_mut();
        states.retain(|(known, _)| *known != text);
        states.insert(0, (text, state));
        states.truncate(STATE_CACHE);
    });
}

/// How `apps/web/src/wasm/index.ts` wraps a state's JSON, `["\u{a0}",<state>]`: the no-break space moves
/// wasm-bindgen's string copy off its per-character JavaScript loop onto `TextEncoder.encodeInto`; for
/// emscripten it is only the shape both modules share. A state's JSON is an object, so plain text never
/// looks like this.
const STATE_ENVELOPE: (&str, &str) = ("[\"\u{a0}\",", "]");

fn unwrapped(state_json: &str) -> &str {
    let (head, tail) = STATE_ENVELOPE;
    state_json
        .strip_prefix(head)
        .and_then(|rest| rest.strip_suffix(tail))
        .unwrap_or(state_json)
}

fn state_of(what: &str, state_json: &str) -> Result<Rc<GameState>, String> {
    let state_json = unwrapped(state_json);
    if let Some(state) = cached_state(state_json) {
        return Ok(state);
    }
    let state: Rc<GameState> = Rc::new(parse(&format!("{what}: the state"), state_json)?);
    remember(state_json.to_owned(), Rc::clone(&state));
    Ok(state)
}

fn returned_state(state: GameState) -> Result<String, String> {
    let text = to_json(&state)?;
    remember(text.clone(), Rc::new(state));
    Ok(text)
}

/// `ReduceResult`'s JSON, `{"state":…,"events":[…]}` plus `"error"` on a refusal (as serde writes it), with
/// the new state cached under its own text.
fn reduce_result_json(result: ReduceResult) -> Result<String, String> {
    let ReduceResult { state, events, error } = result;
    let events = to_json(&events)?;
    let error = match &error {
        Some(message) => format!(",\"error\":{}", to_json(message)?),
        None => String::new(),
    };
    // A refusal hands back the input state, which the cache holds already under the caller's text.
    let state = if error.is_empty() {
        returned_state(state)?
    } else {
        to_json(&state)?
    };
    Ok(format!("{{\"state\":{state},\"events\":{events}{error}}}"))
}

// The setup check

/// The setup checks `create_game`, `fold` and `replay_open` run before the engine: `create_game` panics on a
/// bad setup (SURFACE §6.1) and a panic in WebAssembly is an uncatchable trap. R180's handicaps first, then
/// each deck against its seat's size (R184): the engine's `validate_setup`, messages verbatim; a recorded
/// game's decks are held to the size it was made under. The kind is `create_game`'s `New` or a fold's
/// `Recorded` (R1705003).
fn check_decks(args: &CreateGameArgs, kind: SetupKind) -> Result<(), String> {
    let catalog: &CardDefs = match &args.catalog {
        Some(catalog) => catalog,
        None => engine::registered_catalog(),
    };
    engine::validate_setup(args, catalog, kind).map_err(|error| error.to_string())
}

// Boot and the catalog

pub fn catalog() -> Result<String, String> {
    to_json(engine::registered_catalog())
}

/// The catalog version compiled in from `crates/cards/patches/patches.json` (SURFACE §11.3).
pub fn catalog_version() -> String {
    jackioh_cards::catalog_version().to_string()
}

/// R767000: the shipped versions this module carries for replays, oldest first (in the browser, from
/// `crates/cards/build.rs`'s `BROWSER_CARRIED_FROM` on).
pub fn carried_versions() -> Result<String, String> {
    to_json(&jackioh_cards::carried_versions())
}

// The dungeon run (docs/dungeon-run.md DR14 part C)

// A run-rule refusal is a returned value (`{ "error": … }`, or `run_check_setup`'s nullable reason); only
// unparsable JSON errors.

pub fn run_content() -> Result<String, String> {
    to_json(&jackioh_run::run_catalog_content(engine::registered_catalog()))
}

/// R3496000: `RunContent` for a catalog version: the build's own answers `run_content()`, a carried version
/// `run_catalog_content` over its carried catalog, any other `null` (the store settles it as lost).
pub fn run_content_at(version_json: &str) -> Result<String, String> {
    let version: String = parse("runContentAt: the version", version_json)?;
    if version == jackioh_cards::catalog_version() {
        return run_content();
    }
    match jackioh_cards::shipped_catalog(&version) {
        Some(shipped) => to_json(&jackioh_run::run_catalog_content(shipped.defs())),
        None => Ok("null".to_owned()),
    }
}

pub fn run_check_setup(setup_json: &str, unlocks_json: &str, content_json: &str) -> Result<String, String> {
    let setup: RunSetup = parse("runCheckSetup: the setup", setup_json)?;
    let unlocks: RunUnlocks = parse("runCheckSetup: the unlocks", unlocks_json)?;
    let content: RunContent = parse("runCheckSetup: the content", content_json)?;
    to_json(&jackioh_run::run_check_setup(&setup, &unlocks, &content).err())
}

/// R5737000: how the starting deck fills the level's slots, each slot's count from the lowest.
pub fn run_slot_fill(starter_json: &str, level_json: &str, content_json: &str) -> Result<String, String> {
    let starter: Vec<String> = parse("runSlotFill: the starter", starter_json)?;
    let level: usize = parse("runSlotFill: the level", level_json)?;
    let content: RunContent = parse("runSlotFill: the content", content_json)?;
    to_json(&jackioh_run::run_slot_fill(&starter, level, &content))
}

pub fn run_create(setup_json: &str, unlocks_json: &str, content_json: &str) -> Result<String, String> {
    let setup: RunSetup = parse("runCreate: the setup", setup_json)?;
    let unlocks: RunUnlocks = parse("runCreate: the unlocks", unlocks_json)?;
    let content: RunContent = parse("runCreate: the content", content_json)?;
    outcome("state", jackioh_run::run_create(&setup, &unlocks, &content))
}

pub fn run_reduce(state_json: &str, content_json: &str, action_json: &str) -> Result<String, String> {
    let state: RunState = parse("runReduce: the state", state_json)?;
    let content: RunContent = parse("runReduce: the content", content_json)?;
    let action: RunAction = parse("runReduce: the action", action_json)?;
    outcome("state", jackioh_run::run_reduce(&state, &content, &action))
}

pub fn run_fold(file_json: &str, content_json: &str) -> Result<String, String> {
    let file: RunFile = parse("runFold: the file", file_json)?;
    let content: RunContent = parse("runFold: the content", content_json)?;
    outcome("state", jackioh_run::run_fold(&file, &content))
}

pub fn run_fight_setup(state_json: &str, content_json: &str) -> Result<String, String> {
    let state: RunState = parse("runFightSetup: the state", state_json)?;
    let content: RunContent = parse("runFightSetup: the content", content_json)?;
    to_json(&jackioh_run::run_fight_setup(&state, &content))
}

pub fn run_fight_report(game_json: &str, human_json: &str) -> Result<String, String> {
    let game: ReplayInput = parse("runFightReport: the game", game_json)?;
    let human: PlayerId = parse("runFightReport: the human", human_json)?;
    outcome("action", jackioh_run::run_fight_report(&game, human))
}

pub fn run_score(state_json: &str, content_json: &str) -> Result<String, String> {
    let state: RunState = parse("runScore: the state", state_json)?;
    let content: RunContent = parse("runScore: the content", content_json)?;
    to_json(&jackioh_run::run_score(&state, &content))
}

pub fn run_embers(score_json: &str) -> Result<String, String> {
    let score: i64 = parse("runEmbers: the score", score_json)?;
    to_json(&jackioh_run::run_embers(score))
}

pub fn run_max_hp(state_json: &str, content_json: &str) -> Result<String, String> {
    let state: RunState = parse("runMaxHp: the state", state_json)?;
    let content: RunContent = parse("runMaxHp: the content", content_json)?;
    to_json(&jackioh_run::run_max_hp(&state, &content))
}

pub fn run_shop_prices(state_json: &str, content_json: &str) -> Result<String, String> {
    let state: RunState = parse("runShopPrices: the state", state_json)?;
    let content: RunContent = parse("runShopPrices: the content", content_json)?;
    to_json(&jackioh_run::run_shop_prices(&state, &content))
}

pub fn run_level_cost(level_json: &str) -> Result<String, String> {
    let level: usize = parse("runLevelCost: the level", level_json)?;
    to_json(&jackioh_run::run_level_cost(level))
}

pub fn run_constants() -> Result<String, String> {
    to_json(&jackioh_run::run_constants())
}

pub fn run_seed(source_json: &str) -> Result<String, String> {
    let source: String = parse("runSeed: the source", source_json)?;
    to_json(&jackioh_run::run_seed(&source))
}

pub fn run_daily_seed(date_json: &str, n_json: &str) -> Result<String, String> {
    let date: String = parse("runDailySeed: the date", date_json)?;
    let n: u32 = parse("runDailySeed: the run number", n_json)?;
    to_json(&jackioh_run::run_daily_seed(&date, n))
}

// The Infinite Assault (docs/infinite-assault.md IA1, IA5, IA9)

pub fn assault_day_seed(date_json: &str) -> Result<String, String> {
    let date: String = parse("assaultDaySeed: the date", date_json)?;
    to_json(&jackioh_run::assault_day_seed(&date)?)
}

pub fn assault_catalog_content(catalog_json: &str) -> Result<String, String> {
    let catalog: CardDefs = parse("assaultCatalogContent: the catalog", catalog_json)?;
    to_json(&jackioh_run::assault_catalog_content(&catalog))
}

pub fn assault_placeholder_content(catalog_json: &str) -> Result<String, String> {
    let catalog: CardDefs = parse("assaultPlaceholderContent: the catalog", catalog_json)?;
    to_json(&jackioh_run::assault_placeholder_content(&catalog))
}

/// R4597000: the Assault's content for the browser: `assault_catalog_content`.
pub fn assault_content() -> Result<String, String> {
    to_json(&jackioh_run::assault_catalog_content(engine::registered_catalog()))
}

/// R3496000, R4597000: `AssaultContent` for a catalog version: `assault_content()` for the build's own and a
/// carried one (a snapshot holds only the sets that ship, R1420, and the Assault's content is its own set's
/// cards, so an open attempt deals the same day across a daily patch); `null` for any other.
pub fn assault_content_at(version_json: &str) -> Result<String, String> {
    let version: String = parse("assaultContentAt: the version", version_json)?;
    if version == jackioh_cards::catalog_version() || jackioh_cards::shipped_catalog(&version).is_some() {
        return assault_content();
    }
    Ok("null".to_owned())
}

pub fn assault_day(date_json: &str, content_json: &str) -> Result<String, String> {
    let date: String = parse("assaultDay: the date", date_json)?;
    let content: AssaultContent = parse("assaultDay: the content", content_json)?;
    to_json(&jackioh_run::assault_day(&date, &content)?)
}

pub fn assault_create(setup_json: &str, record_json: &str, day_json: &str) -> Result<String, String> {
    let setup: AssaultSetup = parse("assaultCreate: the setup", setup_json)?;
    let record: AssaultRecord = parse("assaultCreate: the record", record_json)?;
    let day: AssaultDay = parse("assaultCreate: the day", day_json)?;
    outcome("state", jackioh_run::assault_create(&setup, &record, &day))
}

pub fn assault_reduce(state_json: &str, day_json: &str, action_json: &str) -> Result<String, String> {
    let state: AssaultState = parse("assaultReduce: the state", state_json)?;
    let day: AssaultDay = parse("assaultReduce: the day", day_json)?;
    let action: AssaultAction = parse("assaultReduce: the action", action_json)?;
    outcome("state", jackioh_run::assault_reduce(&state, &day, &action))
}

pub fn assault_fight_setup(state_json: &str, day_json: &str) -> Result<String, String> {
    let state: AssaultState = parse("assaultFightSetup: the state", state_json)?;
    let day: AssaultDay = parse("assaultFightSetup: the day", day_json)?;
    to_json(&jackioh_run::assault_fight_setup(&state, &day))
}

pub fn assault_fight_report(game_json: &str, human_json: &str) -> Result<String, String> {
    let game: ReplayInput = parse("assaultFightReport: the game", game_json)?;
    let human: PlayerId = parse("assaultFightReport: the human", human_json)?;
    outcome("action", jackioh_run::assault_fight_report(&game, human))
}

pub fn assault_record(record_json: &str, state_json: &str) -> Result<String, String> {
    let record: AssaultRecord = parse("assaultRecord: the record", record_json)?;
    let state: AssaultState = parse("assaultRecord: the state", state_json)?;
    to_json(&jackioh_run::assault_record(&record, &state))
}

pub fn assault_fold(file_json: &str, day_json: &str) -> Result<String, String> {
    let file: AssaultFile = parse("assaultFold: the file", file_json)?;
    let day: AssaultDay = parse("assaultFold: the day", day_json)?;
    outcome("state", jackioh_run::assault_fold(&file, &day))
}

pub fn assault_constants() -> Result<String, String> {
    to_json(&jackioh_run::assault_constants())
}

/// The day's Assault deck: practice's fresh random deck for a human (R258's draw, `banned: []`), seeded
/// `{day seed}-deck`, no lean (IA5).
pub fn assault_day_deck(date_json: &str) -> Result<String, String> {
    let date: String = parse("assaultDayDeck: the date", date_json)?;
    let day_seed = jackioh_run::assault_day_seed(&date)?;
    let seed = format!("{day_seed}-deck");
    let mut rng = Rng::new(&seed, 0);
    let deck = jackioh_ai::build_ai_deck(&mut rng, DECK_SIZE, &day_deck_options());
    to_json(&deck)
}

/// R258: a human's random deck: no shadow ban and no gated set, whatever the AI's own defaults hold.
fn day_deck_options() -> jackioh_ai::AiDeckOptions {
    jackioh_ai::AiDeckOptions {
        banned: Some(Vec::new()),
        gated_sets: Some(Vec::new()),
        ..Default::default()
    }
}

// The engine (SURFACE §6.1)

pub fn create_game(args_json: &str) -> Result<String, String> {
    let args: CreateGameArgs = parse("createGame", args_json)?;
    check_decks(&args, SetupKind::New)?;
    returned_state(engine::create_game(&args))
}

pub fn begin_game(state_json: &str) -> Result<String, String> {
    let state = state_of("beginGame", state_json)?;
    reduce_result_json(engine::begin_game(&state))
}

pub fn reduce(state_json: &str, action_json: &str) -> Result<String, String> {
    let state = state_of("reduce", state_json)?;
    let action: Action = parse("reduce: the action", action_json)?;
    reduce_result_json(engine::reduce(&state, &action))
}

pub fn legal_actions(state_json: &str, player_id: &str) -> Result<String, String> {
    let state = state_of("legalActions", state_json)?;
    to_json(&engine::legal_actions(&state, player(player_id)?))
}

pub fn view_for(state_json: &str, player_id: &str) -> Result<String, String> {
    let state = state_of("viewFor", state_json)?;
    to_json(&engine::view_for(&state, player(player_id)?))
}

pub fn seat_to_act(state_json: &str) -> Result<String, String> {
    let state = state_of("seatToAct", state_json)?;
    Ok(engine::seat_to_act(&state).map_or_else(String::new, |seat| seat.as_str().to_string()))
}

/// SURFACE §5.2's hash.
pub fn hash_state(state_json: &str) -> Result<String, String> {
    let state = state_of("hashState", state_json)?;
    Ok(engine::hash_state(&state))
}

pub fn fold(args_json: &str) -> Result<String, String> {
    // The fold's input is `createGame`'s plus `log`, so the same JSON reads as both.
    let setup: CreateGameArgs = parse("fold", args_json)?;
    check_decks(&setup, SetupKind::Recorded)?;
    let args: FoldArgs = parse("fold", args_json)?;
    to_json(&engine::fold(&args))
}

/// R768: `ReplayOpen`. The setup is checked as `fold` checks it, under the catalog the game was played on
/// (R767000), this build's or a carried one; a game of any other version is refused as `earlier_patch`
/// before its decks are read.
pub fn replay_open(args_json: &str, record_json: &str) -> Result<String, String> {
    let record: ReplayRecord = parse("replayOpen: the record", record_json)?;
    let build = jackioh_cards::catalog_version();
    if let Ok(shipped) = engine::catalog_for(&record.catalog_version, build) {
        let setup: CreateGameArgs = parse("replayOpen", args_json)?;
        engine::with_shipped(shipped, || check_decks(&setup, SetupKind::Recorded))?;
    }
    let args: FoldArgs = parse("replayOpen", args_json)?;
    to_json(&engine::replay_open(&args, &record, build))
}

pub fn replay_page(checkpoints_json: &str, seat: &str, from: u32, count: u32) -> Result<String, String> {
    let checkpoints: ReplayCheckpoints = parse("replayPage: the checkpoints", checkpoints_json)?;
    to_json(&engine::replay_page(
        &checkpoints,
        player(seat)?,
        from as usize,
        count as usize,
    ))
}

/// `LastBoardEntry[]`: the board `seat` takes away (R417, R508).
pub fn last_board_for(state_json: &str, seat: &str) -> Result<String, String> {
    let state = state_of("lastBoardFor", state_json)?;
    to_json(&engine::last_board_for(&state, player(seat)?))
}

/// `"p1"` or `"p2"`: the seat the player who began in `home` plays now (R677).
pub fn seat_played_by(state_json: &str, home: &str) -> Result<String, String> {
    let state = state_of("seatPlayedBy", state_json)?;
    Ok(engine::seat_played_by(&state, player(home)?).as_str().to_string())
}

pub fn find_instance(state_json: &str, instance_id: &str) -> Result<String, String> {
    let state = state_of("findInstance", state_json)?;
    to_json(&engine::find_instance(&state, instance_id))
}

/// R3100000: `CombatForecast`, `{ attacks: AttackForecast[], lethal }`: what each attack `seat` may declare
/// would do, as the board shows it, for the tutorial's coach. Reads nothing a seat could not see, and no
/// clock.
pub fn combat_forecast(state_json: &str, seat: &str) -> Result<String, String> {
    let state = state_of("combatForecast", state_json)?;
    to_json(&engine::combat_forecast(&state, player(seat)?))
}

/// `EmoteId[]`: emote hand `seat` is dealt for `seed` (R1341), matching the match actor (R1342).
pub fn deal_emote_hand(seed: &str, seat: &str) -> Result<String, String> {
    to_json(&engine::deal_emote_hand(seed, player(seat)?))
}

/// R1420's preview, in the browser: from this call on, for the module's life, `sets` (`SetName[]`) count as
/// sets that ship, as the testkit's `preview_sets` does. Only a module built with the `preview` feature can
/// (development, unit-test and e2e builds, not production); any other refuses a set.
pub fn preview_sets(sets_json: &str) -> Result<(), String> {
    let sets: Vec<engine::SetName> = parse("previewSets: the sets", sets_json)?;
    preview(&sets)
}

#[cfg(feature = "preview")]
fn preview(sets: &[engine::SetName]) -> Result<(), String> {
    // The guard ends the preview when it drops; the module keeps it instead.
    std::mem::forget(engine::testkit::preview_sets(sets));
    Ok(())
}

// The stand-in has a module of its own, so a mutant of it is named apart from the real body's, which the
// default build (cargo-mutants' included) compiles out.
#[cfg(not(feature = "preview"))]
mod preview_stub {
    use jackioh_engine as engine;

    pub(super) fn preview(sets: &[engine::SetName]) -> Result<(), String> {
        if sets.is_empty() {
            return Ok(());
        }
        Err(
            "previewSets: this module was built without the `preview` feature, so it previews no set (R1420)"
                .to_owned(),
        )
    }
}

#[cfg(not(feature = "preview"))]
use preview_stub::preview;

// The AI (SURFACE §9)

/// Whether `seat` owes an action the AI should take now (R187, R188).
pub fn ai_to_act(state_json: &str, seat: &str) -> Result<bool, String> {
    let state = state_of("aiToAct", state_json)?;
    Ok(jackioh_ai::ai_to_act(&state, player(seat)?))
}

/// R3498000: a host's clock for one search: the deadline and the wrap-up `AI_WRAP_UP_SHARE` of the way
/// there from the call's start. None for `deadline_ms <= 0`: no clock is read.
struct SearchClock {
    deadline_ms: f64,
    wrap_up_ms: f64,
    now_ms: fn() -> f64,
}

impl SearchClock {
    fn begin(deadline_ms: f64, now_ms: fn() -> f64) -> Option<SearchClock> {
        if deadline_ms <= 0.0 {
            return None;
        }
        let began = now_ms();
        let left_ms = (deadline_ms - began).max(0.0) as i64;
        Some(SearchClock {
            deadline_ms,
            wrap_up_ms: began + jackioh_ai::wrap_up_after_ms(left_ms) as f64,
            now_ms,
        })
    }

    fn should_stop(&self) -> bool {
        (self.now_ms)() >= self.deadline_ms
    }

    fn wrap_up(&self) -> bool {
        (self.now_ms)() >= self.wrap_up_ms
    }
}

type ClockPoll<'a> = Option<&'a dyn Fn() -> bool>;

fn clocked<'a>(
    clock: Option<&SearchClock>,
    stop: &'a dyn Fn() -> bool,
    wrap: &'a dyn Fn() -> bool,
) -> (ClockPoll<'a>, ClockPoll<'a>) {
    match clock {
        Some(_) => (Some(stop), Some(wrap)),
        None => (None, None),
    }
}

/// `ai_decide`'s options: the AI's own stream, where it stands, and the budget (default `AI_BUDGET`).
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct DecideOptions {
    rng_seed: String,
    rng_cursor: u32,
    #[serde(default)]
    budget: Option<jackioh_ai::SearchBudget>,
}

/// `{ decision: Decision | null, rngCursor }`. The AI draws only from its own stream, rebuilt from
/// `(rngSeed, rngCursor)`; the cursor it stopped at comes back. Once `now_ms()` passes `deadline_ms` the
/// search answers with its best so far, and past its wrap-up its beam stops so the reply and the other
/// worlds still run (R3498000, `SearchClock`);
/// `deadline_ms <= 0` means no clock: the decision depends only on `(state, seed, cursor, budget)`.
pub fn ai_decide(
    state_json: &str,
    seat: &str,
    options_json: &str,
    deadline_ms: f64,
    now_ms: fn() -> f64,
) -> Result<String, String> {
    // The clock starts before the parse, which the time limit covers.
    let clock = SearchClock::begin(deadline_ms, now_ms);
    let state = state_of("decide", state_json)?;
    let seat = player(seat)?;
    let request: DecideOptions = parse("decide: the options", options_json)?;
    let stop = || clock.as_ref().is_some_and(SearchClock::should_stop);
    let wrap = || clock.as_ref().is_some_and(SearchClock::wrap_up);
    let (should_stop, wrap_up) = clocked(clock.as_ref(), &stop, &wrap);
    let mut options = jackioh_ai::AiOptions {
        rng: Rng::new(&request.rng_seed, request.rng_cursor),
        budget: request.budget.unwrap_or(jackioh_ai::AI_BUDGET),
        should_stop,
        wrap_up,
    };
    let decision = jackioh_ai::decide(&state, seat, &mut options);
    to_json(&json!({ "decision": decision, "rngCursor": options.rng.cursor() }))
}

/// R2102000: whether `seat` has a sure win this turn by what it can see, the practice AI's lethal hint. A
/// search still running past `deadline_ms` lights nothing; `deadline_ms <= 0` means no clock.
pub fn lethal_hint(
    state_json: &str,
    seat: &str,
    deadline_ms: f64,
    now_ms: fn() -> f64,
) -> Result<bool, String> {
    let state = state_of("lethalHint", state_json)?;
    let seat = player(seat)?;
    let clock = move || now_ms() >= deadline_ms;
    let should_stop = if deadline_ms > 0.0 {
        Some(&clock as &dyn Fn() -> bool)
    } else {
        None
    };
    Ok(jackioh_ai::lethal_hint(&state, seat, should_stop))
}

/// `{ deck, rngCursor }`. Every key but `rngSeed`, `rngCursor` and `size` is `AiDeckOptions`' own: an absent
/// `banned` (the shadow ban), absent `theme` (roll one), `null` one (none) and absent `leanSet` (no lean,
/// R1370) keep their meanings.
pub fn build_ai_deck(options_json: &str) -> Result<String, String> {
    let mut request: serde_json::Map<String, Value> = parse("buildAiDeck", options_json)?;
    let seed = match request.remove("rngSeed") {
        Some(Value::String(seed)) => seed,
        _ => return Err("buildAiDeck: \"rngSeed\" must be a string".to_owned()),
    };
    let cursor = match request.remove("rngCursor") {
        None => 0,
        Some(value) => match value.as_u64().and_then(|n| u32::try_from(n).ok()) {
            Some(cursor) => cursor,
            None => return Err("buildAiDeck: \"rngCursor\" must be a whole number".to_owned()),
        },
    };
    let size = match request.remove("size").and_then(|value| value.as_i64()) {
        Some(size) => i32::try_from(size).map_err(|_| "buildAiDeck: \"size\" is out of range".to_owned())?,
        None => return Err("buildAiDeck: \"size\" must be a whole number".to_owned()),
    };
    let options: jackioh_ai::AiDeckOptions = serde_json::from_value(Value::Object(request))
        .map_err(|error| format!("buildAiDeck: the options: {error}"))?;
    let mut rng = Rng::new(&seed, cursor);
    let deck = jackioh_ai::build_ai_deck(&mut rng, size, &options);
    to_json(&json!({ "deck": deck, "rngCursor": rng.cursor() }))
}

/// `{ action: ActionBody | null, rngCursor }`: §10.7's random policy (`jackioh_ai::random_action`'s default
/// skip set), drawing from `(rng_seed, rng_cursor)`.
pub fn choose_action(
    state_json: &str,
    seat: &str,
    rng_seed: &str,
    rng_cursor: f64,
) -> Result<String, String> {
    let state = state_of("chooseAction", state_json)?;
    let seat = player(seat)?;
    if !((0.0..=f64::from(u32::MAX)).contains(&rng_cursor) && rng_cursor.fract() == 0.0) {
        return Err("chooseAction: the cursor must be a whole number".to_owned());
    }
    let mut rng = Rng::new(rng_seed, rng_cursor as u32);
    let action = jackioh_ai::random_action(&state, seat, &mut rng);
    to_json(&json!({ "action": action, "rngCursor": rng.cursor() }))
}

/// R6823000: `jackioh_ai::ai_competence` of `card_id`, the card statistics' AI competence (SPEC §9.11):
/// `{ percent, level, levelPenalty, sweep, sweepPenalty }`, or `null` for a definition with no figure.
pub fn ai_competence(card_id: &str) -> Result<String, String> {
    to_json(&jackioh_ai::ai_competence(card_id))
}

// The engine's tables the web's tests read (`subsystems.*`)

/// ME-CRAFT (Meditative #17, R880): the engine's verdict on a recipe at the chosen cost, so the client
/// decides nothing (CLAUDE.md rule 7). `prompt_json` is the open prompt's `{ craftMode, craftOffer }`: the
/// mode's frame and points (R3043000) and the offer's blocks (R1563007).
pub fn craft_preview(recipe_json: &str, cost: f64, prompt_json: &str) -> Result<String, String> {
    let recipe: CraftRecipe = parse("craftPreview: the recipe", recipe_json)?;
    if !(0.0..=f64::from(i32::MAX)).contains(&cost) || cost.fract() != 0.0 {
        return Err("craftPreview: the cost must be a whole number".to_owned());
    }
    let prompt: CraftPrompt = parse("craftPreview: the prompt", prompt_json)?;
    to_json(&engine::subsystems::craft::craft_preview_for(
        &recipe,
        cost as i32,
        prompt.craft_mode,
        prompt.craft_offer.as_ref(),
    ))
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct CraftPrompt {
    #[serde(default)]
    craft_mode: Option<engine::CraftMode>,
    #[serde(default)]
    craft_offer: Option<engine::CraftOffer>,
}

pub fn engine_tables() -> Result<String, String> {
    use jackioh_engine::subsystems::{
        call_to_chaos, call_to_chaos_meditative, call_to_chaos_plus, hero_power,
    };

    let chaos_effects: Vec<Value> = call_to_chaos::CHAOS_EFFECTS
        .iter()
        .map(|effect| json!({ "label": effect.label }))
        .collect();
    let chaos_plus_effects: Vec<Value> = call_to_chaos_plus::CHAOS_PLUS_EFFECTS
        .iter()
        .map(|effect| json!({ "label": effect.label }))
        .collect();
    let chaos_med_effects: Vec<Value> = call_to_chaos_meditative::CHAOS_MED_EFFECTS
        .iter()
        .map(|effect| json!({ "label": effect.label }))
        .collect();
    let hero_powers: Vec<Value> = hero_power::HERO_POWERS
        .iter()
        .map(|power| {
            json!({
                "name": power.name,
                "x": power.x,
                "title": power.title,
                "radiantTitle": power.radiant_title,
                "label": power.label,
                "radiantLabel": power.radiant_label,
            })
        })
        .collect();
    let hero_power_names: Vec<Value> = hero_powers.iter().map(|power| power["name"].clone()).collect();
    to_json(&json!({
        "chaosEffects": chaos_effects,
        "chaosPlusEffects": chaos_plus_effects,
        "chaosMedEffects": chaos_med_effects,
        "heroPowerNames": hero_power_names,
        "heroPowers": hero_powers,
    }))
}

// The validator (SPEC §9.4: one module, client and server)

/// `checkDeckDraft`'s input as it crosses: `deckable` is every distinct card id of `cards` that the page's
/// `isDeckable` accepted; `portraitKnown` is `isPortrait(portrait)`, absent with none (D5 then has nothing
/// to check).
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeckDraftRequest {
    name: String,
    cards: Vec<String>,
    deckable: Vec<String>,
    #[serde(default)]
    portrait: Option<String>,
    #[serde(default)]
    portrait_known: Option<bool>,
    name_max_length: usize,
}

fn check_deck_draft(input_json: &str) -> Result<String, String> {
    use jackioh_engine::validator;

    let request: DeckDraftRequest = parse("checkDeckDraft", input_json)?;
    let deckable = request.deckable;
    let is_deckable = move |card_id: &str| deckable.iter().any(|id| id == card_id);
    let known = request.portrait_known.unwrap_or(true);
    let is_portrait = move |_portrait: &str| known;
    let input = validator::DeckDraftInput {
        name: request.name,
        cards: request.cards,
        is_deckable: &is_deckable,
        portrait: request.portrait,
        is_portrait: request
            .portrait_known
            .map(|_| &is_portrait as &dyn Fn(&str) -> bool),
        name_max_length: request.name_max_length,
    };
    to_json(&validator::check_deck_draft(&input))
}

/// A loadout input (`DeckInput`, `LoadoutInput`) whose `catalog.cards` may hold partial definitions. The
/// rules read only `name`, `token` and `tags` (L3, `validator.rs`), but `CardDef` requires every field, so
/// each definition is laid over a registered one with `token: false` and no tags.
fn parse_loadout_input<T: DeserializeOwned>(call: &str, input_json: &str) -> Result<T, String> {
    let mut input: Value = parse(call, input_json)?;
    if let Some(cards) = input.pointer_mut("/catalog/cards").and_then(Value::as_object_mut) {
        let mut template = engine::registered_catalog()
            .values()
            .next()
            .map(|def| serde_json::to_value(def).unwrap_or(Value::Null))
            .and_then(|value| value.as_object().cloned())
            .unwrap_or_default();
        template.insert("token".to_owned(), Value::Bool(false));
        template.insert("tags".to_owned(), json!([]));
        for (card_id, def) in cards.iter_mut() {
            let Some(given) = def.as_object() else { continue };
            let mut complete = template.clone();
            complete.insert("id".to_owned(), Value::String(card_id.clone()));
            for (key, value) in given {
                complete.insert(key.clone(), value.clone());
            }
            *def = Value::Object(complete);
        }
    }
    serde_json::from_value(input).map_err(|error| format!("{call}: {error}"))
}

/// One validator call by its TypeScript name; input and output are that function's argument and result as
/// JSON (SURFACE §10.1). `checkDeckDraft` takes `DeckDraftRequest` above.
pub fn validator(call: &str, input_json: &str) -> Result<String, String> {
    use jackioh_engine::validator;

    match call {
        "validateDeck" => {
            let input: validator::DeckInput = parse_loadout_input(call, input_json)?;
            to_json(&validator::validate_deck(&input))
        }
        "validateLoadout" => {
            let input: validator::LoadoutInput = parse_loadout_input(call, input_json)?;
            to_json(&validator::validate_loadout(&input))
        }
        "validateTrio" => {
            let input: validator::LoadoutInput = parse_loadout_input(call, input_json)?;
            to_json(&validator::validate_trio(&input))
        }
        "checkDeckDraft" => check_deck_draft(input_json),
        "checkTrioDraft" => {
            let input: validator::TrioDraftInput = parse(call, input_json)?;
            to_json(&validator::check_trio_draft(&input))
        }
        "checkImportRoom" => {
            let input: validator::ImportRoomInput = parse(call, input_json)?;
            to_json(&validator::check_import_room(&input))
        }
        "trioConflicts" => {
            let decks: Vec<validator::LoadoutDeck> = parse(call, input_json)?;
            to_json(&validator::trio_conflicts(&decks))
        }
        "normalizeName" => {
            let raw: String = parse(call, input_json)?;
            to_json(&validator::normalize_name(&raw))
        }
        other => Err(format!("validator: no such call {other:?}")),
    }
}

// The Conquest series rules (SPEC §9.5, R330 to R337)

/// One call of `jackioh_shared::series`: a `SeriesCall` in, a `SeriesAnswer` (`row`, `refused`, or the read)
/// out. The host holds the `SeriesRow` and passes the time in (`crates/shared/README.md`, the host
/// contract). A rules refusal is the returned `refused`.
pub fn series(call_json: &str) -> Result<String, String> {
    let call: jackioh_shared::series::SeriesCall = parse("series: the call", call_json)?;
    to_json(&jackioh_shared::series::apply(&call))
}

// The loadout visibility rule (SPEC §10.8, R1834003, R3013002)

/// One call of `jackioh_shared::loadout`, the rule that keeps a decklist from leaking through a seat's
/// cosmetics: a `LoadoutCall` in, a `LoadoutAnswer` (`dealt`, `shown` or `due`) out. The host holds the
/// match's deal and each receiver's `sent` set (`crates/shared/README.md`, the host contract).
pub fn loadout(call_json: &str) -> Result<String, String> {
    let call: jackioh_shared::loadout::LoadoutCall = parse("loadout: the call", call_json)?;
    to_json(&jackioh_shared::loadout::apply(&call))
}

// What a card face prints

/// One call of `jackioh_shared::face`: a `FaceCall` in, a `FaceAnswer` out. The catalog is the one `init`
/// registered; the locale is an argument; the answer is final text as spans.
pub fn face(call_json: &str) -> Result<String, String> {
    let call: jackioh_shared::face::FaceCall = parse("face: the call", call_json)?;
    to_json(&jackioh_shared::face::apply(&call))
}

// The game log's lines

/// One call of `jackioh_shared::log`: a `LogCall` in, a `LogAnswer` out. The catalog is the one `init`
/// registered; the locale is an argument; each line is final text as spans naming only what the view lets
/// its viewer read.
pub fn log(call_json: &str) -> Result<String, String> {
    let call: jackioh_shared::log::LogCall = parse("log: the call", call_json)?;
    to_json(&jackioh_shared::log::apply(&call))
}

// The match host's machine (SPEC §9.2, §9.3, §9.5)

/// One call of `jackioh_shared::host`: a `HostCall` in, a `HostAnswer` out. The host holds the `DuelHost` as
/// JSON, passes the time in and carries out the outputs in order (`crates/shared/README.md`, the host
/// contract). The machine reduces under the catalog this module registered.
pub fn host(call_json: &str) -> Result<String, String> {
    let call: jackioh_shared::host::boundary::HostCall = parse("host: the call", call_json)?;
    jackioh_cards::register_all();
    to_json(&jackioh_shared::host::boundary::apply(call))
}

// The ranked ladder (SPEC §9.12, R603–R612)

/// One call of `jackioh_shared::ranked`: a `RankedCall` in, a `RankedAnswer` out. The host holds the
/// records, passes the time and the season's dates in and writes what the answer says.
pub fn ranked(call_json: &str) -> Result<String, String> {
    let call: jackioh_shared::ranked::RankedCall = parse("ranked: the call", call_json)?;
    to_json(&jackioh_shared::ranked::apply(&call))
}

// The ladder bots (SPEC §9.12, R1452)

/// One call of `jackioh_shared::bots`: a `BotCall` in, a `BotAnswer` out. The host reads its store into
/// plain records and writes what comes out. The deals read the catalog this module registered.
pub fn bots(call_json: &str) -> Result<String, String> {
    let call: jackioh_shared::bots::boundary::BotCall = parse("bots: the call", call_json)?;
    jackioh_cards::register_all();
    to_json(&jackioh_shared::bots::boundary::apply(call))
}

/// The move a ladder bot owes: a `DecideCall` in, the `BotChoice` to feed back as `decided` out. Past
/// `deadline_ms` the search answers with its best so far, its beam wrapped up as `ai_decide`'s is
/// (R3498000); `deadline_ms <= 0` means no clock.
pub fn bot_decide(call_json: &str, deadline_ms: f64, now_ms: fn() -> f64) -> Result<String, String> {
    let clock = SearchClock::begin(deadline_ms, now_ms);
    let call: jackioh_shared::host::boundary::DecideCall = parse("botDecide: the call", call_json)?;
    jackioh_cards::register_all();
    let stop = || clock.as_ref().is_some_and(SearchClock::should_stop);
    let wrap = || clock.as_ref().is_some_and(SearchClock::wrap_up);
    let (should_stop, wrap_up) = clocked(clock.as_ref(), &stop, &wrap);
    match jackioh_shared::host::boundary::decide(&call, should_stop, wrap_up) {
        Some(choice) => to_json(&choice),
        None => Err(format!(
            "botDecide: no bot plays at {} in this host",
            call.request.home
        )),
    }
}

// The collection economy's decisions (SPEC §14.3 to §14.7)

/// One call of `jackioh_shared::economy`: an `EconomyCall` in, an `EconomyAnswer` out. The host reads the
/// records from its store, passes the seed and the time in and writes the grants back. A pool, registry or
/// catalog version a call leaves out is the one compiled in. A rules refusal is the returned `refused`.
pub fn economy(call_json: &str) -> Result<String, String> {
    let call: jackioh_shared::economy::boundary::EconomyCall = parse("economy: the call", call_json)?;
    to_json(&jackioh_shared::economy::boundary::apply(&call))
}

// Duos co-op (SPEC S4, S8): the bodies over two duels, for `/dev/duos`'s hotseat; their states are not
// cached. Only the `duos` feature builds them (`scripts/build-wasm.sh`, `JACKIOH_WASM_DUOS=1`, apps/web's
// `predev`); without it each body answers the reason, as `preview_sets` does without `preview`.

#[cfg(feature = "duos")]
mod duos_bodies {
    use std::str::FromStr;

    use jackioh_engine::duos::{self as duos_engine, DuosReduceResult, DuosState};
    use jackioh_engine::wire::{
        DUOS_SEATS, DuosAction, DuosCreateOptions, DuosDecks, DuosHandicaps, DuosSeat,
    };
    use jackioh_engine::{self as engine, CardDefs, DECK_SIZE, Handicap};

    use super::{parse, to_json, unwrapped};

    /// `"a1"`, `"a2"`, `"b1"` or `"b2"`; anything else is refused with `DuosSeat`'s own message.
    fn duos_seat(text: &str) -> Result<DuosSeat, String> {
        DuosSeat::from_str(text).map_err(|error| error.to_string())
    }

    fn duos_deck(decks: &DuosDecks, seat: DuosSeat) -> &[String] {
        match seat {
            DuosSeat::A1 => &decks.a1,
            DuosSeat::A2 => &decks.a2,
            DuosSeat::B1 => &decks.b1,
            DuosSeat::B2 => &decks.b2,
        }
    }

    /// The handicap a seat's options name, if any (§9.9; absent is a human's).
    fn duos_handicap(handicaps: Option<&DuosHandicaps>, seat: DuosSeat) -> Option<&Handicap> {
        let handicaps = handicaps?;
        match seat {
            DuosSeat::A1 => handicaps.a1.as_ref(),
            DuosSeat::A2 => handicaps.a2.as_ref(),
            DuosSeat::B1 => handicaps.b1.as_ref(),
            DuosSeat::B2 => handicaps.b2.as_ref(),
        }
    }

    /// The setup check for the four seats, in order (every handicap, then every deck against its seat's
    /// size): each duel is a `create_game`, which panics on a bad setup, so a refusal is named here.
    fn check_duos_setup(options: &DuosCreateOptions) -> Result<(), String> {
        let catalog: &CardDefs = match &options.catalog {
            Some(catalog) => catalog,
            None => engine::registered_catalog(),
        };
        let handicaps = options.handicaps.as_ref();
        for seat in DUOS_SEATS {
            if let Some(handicap) = duos_handicap(handicaps, seat) {
                engine::validate_handicap(handicap, seat.as_str()).map_err(|error| error.to_string())?;
            }
        }
        for seat in DUOS_SEATS {
            let size = duos_handicap(handicaps, seat).map_or(DECK_SIZE, |handicap| handicap.deck_size);
            engine::validate_deck(duos_deck(&options.decks, seat), catalog, seat.as_str(), size)
                .map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    fn duos_state_of(what: &str, state_json: &str) -> Result<DuosState, String> {
        parse(&format!("{what}: the state"), unwrapped(state_json))
    }

    fn duos_reduce_result_json(result: DuosReduceResult) -> Result<String, String> {
        let DuosReduceResult { state, events, error } = result;
        let state = to_json(&state)?;
        let events = to_json(&events)?;
        let error = match &error {
            Some(refusal) => format!(",\"error\":{}", to_json(&refusal.to_string())?),
            None => String::new(),
        };
        Ok(format!("{{\"state\":{state},\"events\":{events}{error}}}"))
    }

    pub fn duos_create(options_json: &str) -> Result<String, String> {
        let options: DuosCreateOptions = parse("duosCreate", options_json)?;
        check_duos_setup(&options)?;
        to_json(&duos_engine::duos_create(&options))
    }

    pub fn duos_begin(state_json: &str) -> Result<String, String> {
        let state = duos_state_of("duosBegin", state_json)?;
        duos_reduce_result_json(duos_engine::duos_begin(&state))
    }

    /// `{ state, events, error? }` for one `DuosAction`; an illegal one is refused in `error`, never thrown.
    pub fn duos_reduce(state_json: &str, action_json: &str) -> Result<String, String> {
        let state = duos_state_of("duosReduce", state_json)?;
        let action: DuosAction = parse("duosReduce: the action", action_json)?;
        duos_reduce_result_json(duos_engine::duos_reduce(&state, &action))
    }

    pub fn duos_legal_actions(state_json: &str, seat: &str) -> Result<String, String> {
        let state = duos_state_of("duosLegalActions", state_json)?;
        to_json(&duos_engine::duos_legal_actions(&state, duos_seat(seat)?))
    }

    /// `DuosView`: the only window the client has onto a Duos game (B23).
    pub fn duos_view_for(state_json: &str, seat: &str) -> Result<String, String> {
        let state = duos_state_of("duosViewFor", state_json)?;
        to_json(&duos_engine::duos_view_for(&state, duos_seat(seat)?))
    }
}

// The stand-ins are named apart from the real bodies (`duos_stubs`, `duos_bodies`), so a mutant of one is
// told from a mutant of the other, which the default build (cargo-mutants' included) compiles out.
#[cfg(not(feature = "duos"))]
mod duos_stubs {
    fn absent(what: &str) -> String {
        format!(
            "{what}: this module was built without the `duos` feature, which only development builds turn on (/dev/duos)"
        )
    }

    pub fn duos_create(_options_json: &str) -> Result<String, String> {
        Err(absent("duosCreate"))
    }

    pub fn duos_begin(_state_json: &str) -> Result<String, String> {
        Err(absent("duosBegin"))
    }

    pub fn duos_reduce(_state_json: &str, _action_json: &str) -> Result<String, String> {
        Err(absent("duosReduce"))
    }

    pub fn duos_legal_actions(_state_json: &str, _seat: &str) -> Result<String, String> {
        Err(absent("duosLegalActions"))
    }

    pub fn duos_view_for(_state_json: &str, _seat: &str) -> Result<String, String> {
        Err(absent("duosViewFor"))
    }
}

#[cfg(feature = "duos")]
pub use duos_bodies::{duos_begin, duos_create, duos_legal_actions, duos_reduce, duos_view_for};
#[cfg(not(feature = "duos"))]
pub use duos_stubs::{duos_begin, duos_create, duos_legal_actions, duos_reduce, duos_view_for};

#[cfg(test)]
mod engine_body_tests {
    use super::*;

    fn args(seed: &str) -> String {
        jackioh_cards::register_all();
        let deck = |rng_seed: &str| -> Value {
            let options = json!({ "rngSeed": rng_seed, "size": engine::config::DECK_SIZE }).to_string();
            let built: Value = serde_json::from_str(&build_ai_deck(&options).unwrap()).unwrap();
            built["deck"].clone()
        };
        json!({ "seed": seed, "decks": [deck("deck-a"), deck("deck-b")] }).to_string()
    }

    /// SURFACE §6.1.
    #[test]
    fn engine_bodies_answer_the_engines_results_as_serde_writes_them() {
        let text = args("bodies");
        let setup: CreateGameArgs = serde_json::from_str(&text).unwrap();
        let state = engine::create_game(&setup);
        let created = create_game(&text).unwrap();
        assert_eq!(created, to_json(&state).unwrap());

        let begun = engine::begin_game(&state);
        assert_eq!(begin_game(&created).unwrap(), to_json(&begun).unwrap());

        let action = json!({ "type": "play", "instanceId": "no-such-card", "playerId": "p1", "nonce": "n" });
        let refused = engine::reduce(&begun.state, &serde_json::from_value(action.clone()).unwrap());
        assert!(refused.error.is_some(), "no card is no-such-card");
        let answered = reduce(&to_json(&begun.state).unwrap(), &action.to_string()).unwrap();
        assert_eq!(answered, to_json(&refused).unwrap());
    }

    #[test]
    fn create_game_refuses_a_short_deck_with_the_engines_message() {
        let mut setup: CreateGameArgs = serde_json::from_str(&args("short")).unwrap();
        setup.decks.0.pop();
        let refusal = engine::validate_setup(&setup, engine::registered_catalog(), SetupKind::New)
            .expect_err("a deck one card short");
        assert_eq!(create_game(&to_json(&setup).unwrap()), Err(refusal.to_string()));
    }

    /// The state cache: a state handed back, bare or enveloped, stays kept beside a second game's.
    #[test]
    fn a_state_handed_back_is_the_one_kept_under_its_text() {
        let a = create_game(&args("cache-a")).unwrap();
        let first = state_of("test", &a).unwrap();
        assert!(Rc::ptr_eq(&first, &state_of("test", &a).unwrap()));
        assert!(Rc::ptr_eq(
            &first,
            &state_of("test", &format!("[\"\u{a0}\",{a}]")).unwrap()
        ));
        create_game(&args("cache-b")).unwrap();
        assert!(Rc::ptr_eq(&first, &state_of("test", &a).unwrap()));
    }

    #[test]
    fn a_text_one_byte_off_is_parsed_not_matched() {
        let a = create_game(&args("cache-a")).unwrap();
        let b = a.replace("\"cache-a\"", "\"cache-b\"");
        assert_eq!((a.len(), a == b), (b.len(), false));
        assert_eq!(state_of("test", &a).unwrap().seed, "cache-a");
        assert_eq!(state_of("test", &b).unwrap().seed, "cache-b");
    }

    /// SURFACE §11.3, R767000.
    #[test]
    fn catalog_bodies_answer_the_catalog_its_version_and_the_carried_versions() {
        jackioh_cards::register_all();
        assert_eq!(catalog().unwrap(), to_json(engine::registered_catalog()).unwrap());
        assert_eq!(catalog_version(), jackioh_cards::catalog_version());
        assert_eq!(
            carried_versions().unwrap(),
            to_json(&jackioh_cards::carried_versions()).unwrap()
        );
    }
}

#[cfg(test)]
mod run_body_tests {
    use super::*;

    /// R3496000: the build's content, a carried version's over its catalog, or `null` for another.
    #[test]
    fn r3496000_run_content_at_answers_the_builds_content_a_carried_versions_and_null_otherwise() {
        jackioh_cards::register_all();
        let at = |version: &str| run_content_at(&serde_json::to_string(version).unwrap()).unwrap();
        assert_eq!(at(jackioh_cards::catalog_version()), run_content().unwrap());
        let carried = *jackioh_cards::carried_versions()
            .last()
            .expect("the build carries an earlier version");
        let shipped = jackioh_cards::shipped_catalog(carried).expect("a carried version is shipped");
        assert_eq!(
            at(carried),
            to_json(&jackioh_run::run_catalog_content(shipped.defs())).unwrap()
        );
        assert_eq!(at("v0.0.0-unknown"), "null");
    }

    fn content() -> RunContent {
        jackioh_cards::register_all();
        jackioh_run::run_catalog_content(engine::registered_catalog())
    }

    /// Unlocks at the ladder's top, so any Common/Rare ordering of the starter is valid.
    fn unlocks() -> RunUnlocks {
        RunUnlocks {
            level: jackioh_run::run_constants().slot_ladder.len(),
            cards: Vec::new(),
            artifacts: Vec::new(),
            owned: None,
        }
    }

    fn setup(content: &RunContent) -> RunSetup {
        RunSetup {
            seed: jackioh_run::run_daily_seed("2026-11-01", 1),
            starter: content.starter_access[..jackioh_run::run_constants().starter_size].to_vec(),
            artifacts: Vec::new(),
            curses: Vec::new(),
        }
    }

    fn state(content: &RunContent) -> RunState {
        jackioh_run::run_create(&setup(content), &unlocks(), content).unwrap()
    }

    fn json_of<T: serde::Serialize>(value: &T) -> String {
        to_json(value).unwrap()
    }

    #[derive(serde::Deserialize)]
    struct StateAnswer {
        state: Option<RunState>,
        error: Option<String>,
    }

    #[derive(serde::Deserialize)]
    struct FightAnswer {
        action: Option<RunAction>,
        error: Option<String>,
    }

    #[test]
    fn run_content_body_serializes_content() {
        let content = content();
        let text = run_content().unwrap();
        assert_eq!(serde_json::from_str::<RunContent>(&text).unwrap(), content);
    }

    #[test]
    fn run_check_setup_body_serializes_null_and_refusal() {
        let content = content();
        let setup = setup(&content);
        let unlocks = unlocks();
        let text = run_check_setup(&json_of(&setup), &json_of(&unlocks), &json_of(&content)).unwrap();
        assert_eq!(serde_json::from_str::<Option<String>>(&text).unwrap(), None);
        let bad = RunSetup {
            seed: "bad".into(),
            ..setup.clone()
        };
        let text = run_check_setup(&json_of(&bad), &json_of(&unlocks), &json_of(&content)).unwrap();
        let reason = serde_json::from_str::<Option<String>>(&text).unwrap().unwrap();
        assert_eq!(
            reason,
            jackioh_run::run_check_setup(&bad, &unlocks, &content).unwrap_err()
        );
    }

    // R5737000: the slot fill crosses as the six counts `jackioh_run::run_slot_fill` answers.
    #[test]
    fn r5737000_run_slot_fill_body_serializes_the_counts() {
        let content = content();
        let setup = setup(&content);
        let text = run_slot_fill(&json_of(&setup.starter), "1", &json_of(&content)).unwrap();
        assert_eq!(
            serde_json::from_str::<Vec<usize>>(&text).unwrap(),
            jackioh_run::run_slot_fill(&setup.starter, 1, &content).to_vec()
        );
        assert!(run_slot_fill("[]", "\"one\"", &json_of(&content)).is_err());
    }

    #[test]
    fn run_create_body_serializes_state_and_refusal() {
        let content = content();
        let setup = setup(&content);
        let unlocks = unlocks();
        let text = run_create(&json_of(&setup), &json_of(&unlocks), &json_of(&content)).unwrap();
        let answer: StateAnswer = serde_json::from_str(&text).unwrap();
        assert_eq!(
            answer.state.unwrap(),
            jackioh_run::run_create(&setup, &unlocks, &content).unwrap()
        );
        assert!(answer.error.is_none());
        let bad = RunSetup {
            seed: "bad".into(),
            ..setup
        };
        let text = run_create(&json_of(&bad), &json_of(&unlocks), &json_of(&content)).unwrap();
        let answer: StateAnswer = serde_json::from_str(&text).unwrap();
        assert!(answer.state.is_none());
        assert_eq!(
            answer.error.unwrap(),
            jackioh_run::run_create(&bad, &unlocks, &content).unwrap_err()
        );
    }

    #[test]
    fn run_reduce_body_serializes_state_and_refusal() {
        let content = content();
        let state = state(&content);
        let go = RunAction::Go { col: 0 };
        let text = run_reduce(&json_of(&state), &json_of(&content), &json_of(&go)).unwrap();
        let answer: StateAnswer = serde_json::from_str(&text).unwrap();
        assert_eq!(
            answer.state.unwrap(),
            jackioh_run::run_reduce(&state, &content, &go).unwrap()
        );
        assert!(answer.error.is_none());
        let text = run_reduce(
            &json_of(&state),
            &json_of(&content),
            &json_of(&RunAction::GainMaxHp),
        )
        .unwrap();
        let answer: StateAnswer = serde_json::from_str(&text).unwrap();
        assert!(answer.state.is_none());
        assert_eq!(
            answer.error.unwrap(),
            jackioh_run::run_reduce(&state, &content, &RunAction::GainMaxHp).unwrap_err()
        );
    }

    #[test]
    fn run_fold_body_serializes_state_and_refusal() {
        let content = content();
        let setup = setup(&content);
        let unlocks = unlocks();
        let file = jackioh_run::RunFile {
            setup: setup.clone(),
            unlocks: unlocks.clone(),
            log: vec![RunAction::Go { col: 0 }],
        };
        let text = run_fold(&json_of(&file), &json_of(&content)).unwrap();
        let answer: StateAnswer = serde_json::from_str(&text).unwrap();
        assert_eq!(
            answer.state.unwrap(),
            jackioh_run::run_fold(&file, &content).unwrap()
        );
        assert!(answer.error.is_none());
        let bad = jackioh_run::RunFile {
            setup,
            unlocks,
            log: vec![RunAction::GainMaxHp],
        };
        let text = run_fold(&json_of(&bad), &json_of(&content)).unwrap();
        let answer: StateAnswer = serde_json::from_str(&text).unwrap();
        assert!(answer.state.is_none());
        assert_eq!(
            answer.error.unwrap(),
            jackioh_run::run_fold(&bad, &content).unwrap_err()
        );
    }

    #[test]
    fn run_fight_setup_body_serializes_option() {
        let content = content();
        let state = state(&content);
        let text = run_fight_setup(&json_of(&state), &json_of(&content)).unwrap();
        assert_eq!(text, "null");
        let after = jackioh_run::run_reduce(&state, &content, &RunAction::Go { col: 0 }).unwrap();
        let text = run_fight_setup(&json_of(&after), &json_of(&content)).unwrap();
        assert_eq!(
            serde_json::from_str::<Option<jackioh_run::RunFightSetup>>(&text).unwrap(),
            jackioh_run::run_fight_setup(&after, &content)
        );
        assert!(jackioh_run::run_fight_setup(&after, &content).is_some());
    }

    #[test]
    fn run_fight_report_body_serializes_refusal() {
        let content = content();
        let state = state(&content);
        let after = jackioh_run::run_reduce(&state, &content, &RunAction::Go { col: 0 }).unwrap();
        let fight = jackioh_run::run_fight_setup(&after, &content).unwrap();
        let game = serde_json::json!({
            "seed": fight.seed,
            "decks": [fight.human_deck, fight.enemy_deck],
            "handicaps": { "p1": fight.human_handicap, "p2": fight.enemy_handicap },
            "deckMarks": { "p1": fight.human_marks },
            "log": [],
        });
        let text = run_fight_report(&json_of(&game), "\"p1\"").unwrap();
        let answer: FightAnswer = serde_json::from_str(&text).unwrap();
        assert!(answer.action.is_none());
        assert!(answer.error.is_some());
    }

    #[test]
    fn run_score_body_serializes_number() {
        let content = content();
        let state = state(&content);
        let text = run_score(&json_of(&state), &json_of(&content)).unwrap();
        assert_eq!(
            serde_json::from_str::<i64>(&text).unwrap(),
            jackioh_run::run_score(&state, &content)
        );
    }

    #[test]
    fn run_embers_body_serializes_number() {
        let text = run_embers("250").unwrap();
        assert_eq!(
            serde_json::from_str::<i64>(&text).unwrap(),
            jackioh_run::run_embers(250)
        );
    }

    #[test]
    fn run_max_hp_body_serializes_number() {
        let content = content();
        let state = state(&content);
        let text = run_max_hp(&json_of(&state), &json_of(&content)).unwrap();
        assert_eq!(
            serde_json::from_str::<i32>(&text).unwrap(),
            jackioh_run::run_max_hp(&state, &content)
        );
    }

    #[test]
    fn run_shop_prices_body_serializes_prices() {
        let content = content();
        let state = state(&content);
        let text = run_shop_prices(&json_of(&state), &json_of(&content)).unwrap();
        assert_eq!(
            serde_json::from_str::<jackioh_run::RunShopPrices>(&text).unwrap(),
            jackioh_run::run_shop_prices(&state, &content)
        );
    }

    #[test]
    fn run_level_cost_body_serializes_option() {
        let text = run_level_cost("1").unwrap();
        assert_eq!(
            serde_json::from_str::<Option<i64>>(&text).unwrap(),
            jackioh_run::run_level_cost(1)
        );
        assert!(jackioh_run::run_level_cost(1).is_some());
        let top = jackioh_run::run_constants().slot_ladder.len().to_string();
        let text = run_level_cost(&top).unwrap();
        assert_eq!(text, "null");
    }

    #[test]
    fn run_constants_body_serializes_constants() {
        let text = run_constants().unwrap();
        assert_eq!(
            serde_json::from_str::<jackioh_run::RunConstants>(&text).unwrap(),
            jackioh_run::run_constants()
        );
    }

    #[test]
    fn run_seed_body_serializes_seed() {
        let text = run_seed("\"anything\"").unwrap();
        assert_eq!(
            serde_json::from_str::<String>(&text).unwrap(),
            jackioh_run::run_seed("anything")
        );
    }

    #[test]
    fn run_daily_seed_body_serializes_seed() {
        let text = run_daily_seed("\"2026-11-01\"", "2").unwrap();
        assert_eq!(
            serde_json::from_str::<String>(&text).unwrap(),
            jackioh_run::run_daily_seed("2026-11-01", 2)
        );
    }
}

#[cfg(test)]
mod assault_body_tests {
    use super::*;

    /// R4597000: the Assault's content is built from the catalog the browser hands over, the set's
    /// cards by tag and assault.json's, so each body answers its `jackioh_run` twin over that catalog.
    #[test]
    fn r4597000_assault_catalog_content_reads_the_catalog_it_is_given() {
        jackioh_cards::register_all();
        let catalog = engine::registered_catalog();
        let text = serde_json::to_string(catalog).unwrap();
        assert_eq!(
            assault_catalog_content(&text).unwrap(),
            to_json(&jackioh_run::assault_catalog_content(catalog)).unwrap()
        );
        assert!(assault_catalog_content("not json").is_err());
    }

    /// R4597000: the shipped stand-ins, built from the catalog it is given as well.
    #[test]
    fn r4597000_assault_placeholder_content_reads_the_catalog_it_is_given() {
        jackioh_cards::register_all();
        let catalog = engine::registered_catalog();
        let text = serde_json::to_string(catalog).unwrap();
        assert_eq!(
            assault_placeholder_content(&text).unwrap(),
            to_json(&jackioh_run::assault_placeholder_content(catalog)).unwrap()
        );
        assert!(assault_placeholder_content("not json").is_err());
    }

    fn json_of<T: serde::Serialize>(value: &T) -> String {
        to_json(value).unwrap()
    }

    #[derive(serde::Deserialize)]
    struct AssaultStateAnswer {
        state: Option<AssaultState>,
        error: Option<String>,
    }

    #[test]
    fn assault_day_seed_prefixes_the_date() {
        let text = assault_day_seed("\"2026-11-23\"").unwrap();
        assert_eq!(
            serde_json::from_str::<String>(&text).unwrap(),
            "assault-2026-11-23"
        );
        assert!(assault_day_seed("\"not-a-date\"").is_err());
    }

    #[test]
    fn assault_day_is_deterministic_and_dates_differ() {
        jackioh_cards::register_all();
        let content = assault_content().unwrap();
        let d1 = assault_day("\"2026-11-23\"", &content).unwrap();
        let d2 = assault_day("\"2026-11-23\"", &content).unwrap();
        assert_eq!(d1, d2);
        let d3 = assault_day("\"2026-11-24\"", &content).unwrap();
        assert_ne!(d1, d3);
    }

    #[test]
    fn assault_day_deck_is_a_stable_human_random_deck() {
        jackioh_cards::register_all();
        let text1 = assault_day_deck("\"2026-11-23\"").unwrap();
        let text2 = assault_day_deck("\"2026-11-23\"").unwrap();
        assert_eq!(text1, text2);
        let deck: Vec<String> = serde_json::from_str(&text1).unwrap();
        assert_eq!(deck.len(), DECK_SIZE as usize);
        let set: std::collections::BTreeSet<_> = deck.iter().collect();
        assert_eq!(set.len(), DECK_SIZE as usize);
        let catalog = engine::registered_catalog();
        for id in &deck {
            let def = catalog
                .get(id)
                .unwrap_or_else(|| panic!("card {id} not in catalog"));
            assert!(engine::catalog::deckable(def), "card {id} is not deckable");
        }
    }

    #[test]
    fn assault_attempt_folds_from_create_through_record() {
        jackioh_cards::register_all();
        let content = assault_content().unwrap();
        let day_text = assault_day("\"2026-11-23\"", &content).unwrap();
        let day_deck_text = assault_day_deck("\"2026-11-23\"").unwrap();
        let deck: Vec<String> = serde_json::from_str(&day_deck_text).unwrap();

        let setup = AssaultSetup {
            date: "2026-11-23".into(),
            deck: deck.clone(),
            source: jackioh_run::AssaultDeckSource::DayDeck,
            start_level: 1,
            attempt: 1,
        };
        let record = AssaultRecord {
            date: "2026-11-23".into(),
            best: 0,
            checkpoints: vec![],
            // R4579002: the day's record at the attempt's start, before it counts.
            attempts: 0,
            repelled_on: None,
        };
        let created_text = assault_create(&json_of(&setup), &json_of(&record), &day_text).unwrap();
        let created: AssaultStateAnswer = serde_json::from_str(&created_text).unwrap();
        let state = created.state.unwrap();
        assert_eq!(state.level, 1);
        assert!(created.error.is_none());

        let fight_action = AssaultAction::Fight;
        let fighting_text = assault_reduce(&json_of(&state), &day_text, &json_of(&fight_action)).unwrap();
        let fighting: AssaultStateAnswer = serde_json::from_str(&fighting_text).unwrap();
        let fighting_state = fighting.state.unwrap();

        let fight_setup_text = assault_fight_setup(&json_of(&fighting_state), &day_text).unwrap();
        let fight_setup: Option<jackioh_run::AssaultFightSetup> =
            serde_json::from_str(&fight_setup_text).unwrap();
        assert_eq!(fight_setup.as_ref().unwrap().human_deck, deck);

        let file = AssaultFile {
            version: jackioh_cards::catalog_version().to_string(),
            setup: setup.clone(),
            record: record.clone(),
            actions: vec![fight_action],
        };
        let folded_text = assault_fold(&json_of(&file), &day_text).unwrap();
        let folded: AssaultStateAnswer = serde_json::from_str(&folded_text).unwrap();
        assert_eq!(folded.state.unwrap(), fighting_state);

        let updated_record_text = assault_record(&json_of(&record), &json_of(&fighting_state)).unwrap();
        let _updated_record: AssaultRecord = serde_json::from_str(&updated_record_text).unwrap();

        let bad_setup = AssaultSetup {
            start_level: 6,
            ..setup
        };
        let bad_create_text = assault_create(&json_of(&bad_setup), &json_of(&record), &day_text).unwrap();
        let bad_create: AssaultStateAnswer = serde_json::from_str(&bad_create_text).unwrap();
        assert!(bad_create.state.is_none());
        assert!(bad_create.error.is_some());

        let ended_state = AssaultState {
            phase: jackioh_run::AssaultPhase::Lost,
            ..state
        };
        let bad_action_text =
            assault_reduce(&json_of(&ended_state), &day_text, &json_of(&AssaultAction::Fight)).unwrap();
        let bad_action: AssaultStateAnswer = serde_json::from_str(&bad_action_text).unwrap();
        assert!(bad_action.state.is_none());
        assert!(bad_action.error.is_some());
    }

    #[test]
    fn assault_content_at_answers_current_and_null_for_unknown() {
        jackioh_cards::register_all();
        let current = assault_content().unwrap();
        let version = serde_json::to_string(jackioh_cards::catalog_version()).unwrap();
        let at_current = assault_content_at(&version).unwrap();
        assert_eq!(at_current, current);
        let unknown = "\"v0.0.0-unknown\"";
        let at_unknown = assault_content_at(unknown).unwrap();
        assert_eq!(at_unknown, "null");
    }

    // R4597000: `assault_content()` is `assault_catalog_content` over the build's catalog (twelve Commanders
    // among them), and a carried version answers the same.
    #[test]
    fn r4597000_the_browser_deals_the_assault_from_the_catalog() {
        jackioh_cards::register_all();
        let catalog = engine::registered_catalog();
        let expected = jackioh_run::assault_catalog_content(catalog);
        assert_eq!(assault_content().unwrap(), to_json(&expected).unwrap());
        assert_eq!(expected.commanders.len(), 12);
        assert!(
            expected
                .cards
                .iter()
                .all(|card| card.id.starts_with("infiniteassault-"))
        );
        // A carried version's snapshot holds no Assault card (R1420) and only the tokens its cards make
        // (R5575000), so it answers the build's own content and an open attempt folds on.
        let carried = jackioh_cards::carried_versions();
        let version = carried.last().expect("the build carries a version");
        let shipped = jackioh_cards::shipped_catalog(version).expect("a carried version's catalog");
        assert!(
            shipped
                .defs()
                .values()
                .all(|def| !def.id.starts_with("infiniteassault-") || def.is_token())
        );
        let at: jackioh_run::AssaultContent =
            serde_json::from_str(&assault_content_at(&serde_json::to_string(version).unwrap()).unwrap())
                .unwrap();
        assert_eq!(at, expected);
        assert_eq!(at.commanders.len(), 12);
    }

    #[test]
    fn assault_constants_body_serializes_the_modes_numbers() {
        assert_eq!(assault_constants(), to_json(&jackioh_run::assault_constants()));
    }

    /// The attempt's first fight, its log empty: a fight not over reports the run's refusal as `error`.
    #[test]
    fn assault_fight_report_body_serializes_the_runs_report() {
        jackioh_cards::register_all();
        let content = assault_content().unwrap();
        let day_text = assault_day("\"2026-11-23\"", &content).unwrap();
        let day: AssaultDay = serde_json::from_str(&day_text).unwrap();
        let deck: Vec<String> = serde_json::from_str(&assault_day_deck("\"2026-11-23\"").unwrap()).unwrap();
        let setup = AssaultSetup {
            date: "2026-11-23".into(),
            deck,
            source: jackioh_run::AssaultDeckSource::DayDeck,
            start_level: 1,
            attempt: 1,
        };
        let record = AssaultRecord {
            date: "2026-11-23".into(),
            best: 0,
            checkpoints: vec![],
            attempts: 0,
            repelled_on: None,
        };
        let state = jackioh_run::assault_create(&setup, &record, &day).unwrap();
        let fighting = jackioh_run::assault_reduce(&state, &day, &AssaultAction::Fight).unwrap();
        let fight = jackioh_run::assault_fight_setup(&fighting, &day).expect("a fight is being played");
        let game = json!({
            "seed": fight.seed,
            "decks": [fight.human_deck, fight.enemy_deck],
            "handicaps": { "p1": fight.human_handicap, "p2": fight.enemy_handicap },
            "log": [],
        });
        let input: ReplayInput = serde_json::from_value(game.clone()).unwrap();
        let refusal =
            jackioh_run::assault_fight_report(&input, PlayerId::P1).expect_err("the fight is not over");
        let answer: Value =
            serde_json::from_str(&assault_fight_report(&game.to_string(), "\"p1\"").unwrap()).unwrap();
        assert_eq!(answer, json!({ "error": refusal }));
    }
}

#[cfg(test)]
mod face_body_tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn face_body_answers_a_face_in_the_asked_locale() {
        jackioh_cards::register_all();
        let ask = |locale: &str| {
            let call = format!(
                r#"{{ "call": "card", "locale": "{locale}", "source": {{ "defId": "core-020", "radiant": false }} }}"#
            );
            serde_json::from_str::<Value>(&face(&call).unwrap()).unwrap()
        };
        let english = ask("en");
        assert_eq!(english["answer"], "face");
        assert_eq!(english["face"]["name"], "Pointmaster");
        assert_eq!(english["face"]["text"]["full"], "Rush, First Strike");
        assert_ne!(ask("zh-CN")["face"]["name"], "Pointmaster");
    }

    #[test]
    fn face_body_answers_the_words_of_a_text_and_the_diff_of_two() {
        jackioh_cards::register_all();
        let text =
            serde_json::from_str::<Value>(&face(r#"{ "call": "text", "text": "Cry: Armor 2" }"#).unwrap())
                .unwrap();
        assert_eq!(text["answer"], "rich");
        assert_eq!(text["text"]["spans"][0]["kind"], "keyword");
        let diff = serde_json::from_str::<Value>(
            &face(r#"{ "call": "wordDiff", "before": "Deal 3 damage.", "after": "Deal 4 damage." }"#)
                .unwrap(),
        )
        .unwrap();
        assert_eq!(diff["added"][0]["start"], 5);
    }

    #[test]
    fn face_body_refuses_a_call_that_does_not_parse() {
        for call in ["", "{}", r#"{ "call": "nothing" }"#] {
            let error = face(call).unwrap_err();
            assert!(error.starts_with("face: the call"), "{call:?}: {error}");
        }
    }
}

#[cfg(test)]
mod log_body_tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn log_body_answers_a_line_for_each_event_in_the_asked_locale() {
        jackioh_cards::register_all();
        let view = r#"{ "viewer": "p1", "turn": 3, "active": "p1", "phase": "main",
            "you": { "player": "p1", "hero": { "health": 30, "armor": 0, "powers": [] },
                "modifiers": [], "mana": { "current": 4, "max": 4 }, "hand": [], "libraryCount": 12,
                "graveyard": [], "exile": [], "resolving": [], "units": [null, null, null, null, null],
                "backrow": [null, null, null, null, null],
                "locks": { "units": [false, false, false, false, false], "backrow": [false, false, false, false, false] },
                "reserved": { "units": [false, false, false, false, false], "backrow": [false, false, false, false, false] },
                "fatigueCount": 0 },
            "opponent": { "player": "p2", "hero": { "health": 30, "armor": 0, "powers": [] },
                "modifiers": [], "mana": { "current": 4, "max": 4 }, "hand": { "count": 4 }, "libraryCount": 12,
                "graveyard": [], "exile": [], "resolving": [], "units": [null, null, null, null, null],
                "backrow": [null, null, null, null, null],
                "locks": { "units": [false, false, false, false, false], "backrow": [false, false, false, false, false] },
                "reserved": { "units": [false, false, false, false, false], "backrow": [false, false, false, false, false] },
                "fatigueCount": 0 },
            "pending": null, "result": null, "clockMs": null,
            "events": [
                { "type": "drawn", "player": "p1", "instanceId": "c1", "defId": "core-011" },
                { "type": "cardResolved", "player": "p2", "instanceId": "c2", "defId": "core-011", "permanent": false, "costPaid": 1 },
                { "type": "cardPlayed", "player": "p2", "instanceId": "c7", "defId": "core-032", "costPaid": 2 }
            ] }"#;
        let ask = |locale: &str| {
            let call = format!(r#"{{ "call": "view", "locale": "{locale}", "view": {view} }}"#);
            serde_json::from_str::<Value>(&log(&call).unwrap()).unwrap()
        };
        let english = ask("en");
        assert_eq!(english["answer"], "lines");
        assert_eq!(english["lines"][0]["text"]["full"], "You drew a card");
        assert_eq!(english["lines"][1], Value::Null);
        assert_eq!(english["lines"][2]["event"], "cardPlayed");
        assert_eq!(english["lines"][2]["card"]["defId"], "core-032");
        assert_ne!(ask("zh-CN")["lines"][0]["text"]["full"], "You drew a card");
        let gap = serde_json::from_str::<Value>(&log(r#"{ "call": "gap" }"#).unwrap()).unwrap();
        assert_eq!(gap["line"]["event"], "gap");
        assert_eq!(gap["line"]["text"]["full"], "Some events may be missing here");
    }

    #[test]
    fn log_body_refuses_a_call_that_does_not_parse() {
        for call in ["", "{}", r#"{ "call": "nothing" }"#] {
            let error = log(call).unwrap_err();
            assert!(error.starts_with("log: the call"), "{call:?}: {error}");
        }
    }
}

#[cfg(test)]
mod series_body_tests {
    use super::*;

    const NEW_SERIES: &str = r#"{
        "call": "newSeries",
        "now": 1700000000000,
        "input": {
            "seriesId": "series-1",
            "firstMatchId": "match-1",
            "sides": [
                { "profileId": "alice", "trio": { "name": "a", "decks": [
                    { "name": "a0", "cards": ["x"] }, { "name": "a1", "cards": ["x"] }, { "name": "a2", "cards": ["x"] } ] } },
                { "profileId": "bob", "trio": { "name": "b", "decks": [
                    { "name": "b0", "cards": ["y"] }, { "name": "b1", "cards": ["y"] }, { "name": "b2", "cards": ["y"] } ] } }
            ],
            "seedBase": "seed",
            "catalogVersion": "v1",
            "ranked": false
        }
    }"#;

    /// The row it answers is the next call's input.
    #[test]
    fn series_body_answers_a_row_and_takes_it_back() {
        let started: Value = serde_json::from_str(&series(NEW_SERIES).unwrap()).unwrap();
        assert_eq!(started["row"]["status"], "picking");
        assert_eq!(started["row"]["version"], 1);

        let pick = json!({
            "call": "pickDeck", "series": started["row"], "seat": "p1", "slot": 1, "now": 1_700_000_000_001_i64,
        });
        let picked: Value = serde_json::from_str(&series(&pick.to_string()).unwrap()).unwrap();
        assert_eq!(picked["row"]["sides"][0]["pick"], 1);
        assert_eq!(picked["row"]["version"], 2);

        let again = json!({
            "call": "pickDeck", "series": picked["row"], "seat": "p1", "slot": 0, "now": 1_700_000_000_002_i64,
        });
        let refused: Value = serde_json::from_str(&series(&again.to_string()).unwrap()).unwrap();
        assert_eq!(refused["refused"]["reason"], "pick_sealed");
    }

    #[test]
    fn series_body_refuses_a_call_that_does_not_parse() {
        for call in ["", "{}", r#"{"call":"nope"}"#, r#"{"call":"beginGame"}"#] {
            let error = series(call).unwrap_err();
            assert!(error.starts_with("series: the call"), "{call:?}: {error}");
        }
    }
}

#[cfg(test)]
mod loadout_body_tests {
    use super::*;

    /// The `sent` set it answers is the next call's input.
    #[test]
    fn loadout_body_answers_the_due_cards_and_the_set_to_keep() {
        let loadouts = json!([
            { "seat": { "table": "t", "field": "f", "cardBack": "b", "foil": "o", "finish": "i", "border": "r" },
              "cards": [{ "cardId": "core-001", "foil": "foil-cracked-ice" }] },
            { "seat": { "table": "t", "field": "f", "cardBack": "b", "foil": "o", "finish": "i", "border": "r" } },
        ]);
        let call = json!({
            "call": "cardsDue", "shown": [["p1", "core-001"], ["p2", "core-002"]], "loadouts": loadouts,
        });
        let due: Value = serde_json::from_str(&loadout(&call.to_string()).unwrap()).unwrap();
        assert_eq!(
            due["due"]["cards"],
            json!([{ "seat": "p1", "cards": [{ "cardId": "core-001", "foil": "foil-cracked-ice" }] }])
        );
        assert_eq!(
            due["due"]["sent"],
            json!([["p1", "core-001"], ["p2", "core-002"]])
        );

        let again = json!({
            "call": "cardsDue", "shown": [["p1", "core-001"]], "loadouts": loadouts, "sent": due["due"]["sent"],
        });
        let again: Value = serde_json::from_str(&loadout(&again.to_string()).unwrap()).unwrap();
        assert_eq!(again["due"]["cards"], json!([]));
    }

    /// R1834002: a seat's loadout as its match starts is the body too.
    #[test]
    fn loadout_body_freezes_a_seat_from_the_picks_a_host_read() {
        let call = json!({
            "call": "freezeSeat", "deckCards": ["core-001", "core-002"],
            "picks": { "stamps": [{ "cardId": "core-001", "stamp": 2 }, { "cardId": "core-009", "stamp": 4 }] },
        });
        let frozen: Value = serde_json::from_str(&loadout(&call.to_string()).unwrap()).unwrap();
        // Only a card the deck deals wears its stamp; a seat that owns nothing wears the defaults.
        assert_eq!(
            frozen["frozen"]["stamps"],
            json!([{ "cardId": "core-001", "stamp": 2 }])
        );
        let defaults: Value =
            serde_json::from_str(&loadout(r#"{"call":"defaultLoadout"}"#).unwrap()).unwrap();
        assert_eq!(frozen["frozen"]["seat"], defaults["frozen"]["seat"]);
        let rows = json!({ "call": "wornStamps", "rows": [
            { "cardId": "core-001", "plays": 20, "level": 2, "stamp": 2 },
            { "cardId": "core-002", "plays": 3, "level": 1, "stamp": 4 },
        ] });
        let worn: Value = serde_json::from_str(&loadout(&rows.to_string()).unwrap()).unwrap();
        assert_eq!(worn["stamps"], json!([{ "cardId": "core-001", "stamp": 2 }]));
    }

    #[test]
    fn loadout_body_refuses_a_call_that_does_not_parse() {
        for call in [
            "",
            "{}",
            r#"{"call":"nope"}"#,
            r#"{"call":"shownDefs","dealt":{}}"#,
        ] {
            let error = loadout(call).unwrap_err();
            assert!(error.starts_with("loadout: the call"), "{call:?}: {error}");
        }
    }
}

#[cfg(test)]
mod ranked_body_tests {
    use super::*;

    #[test]
    fn ranked_body_plans_a_season_and_rates_a_game() {
        let plan = json!({ "call": "planSeason", "patchVersion": "v0.3.1", "seasons": [], "nowMs": 1_700_000_000_000_i64 });
        let planned: Value = serde_json::from_str(&ranked(&plan.to_string()).unwrap()).unwrap();
        assert_eq!(planned["season"]["plan"], "new");
        assert_eq!(planned["season"]["first"], true);
        assert_eq!(planned["season"]["season"]["id"], "v0.3");

        let side = |id: &str| {
            json!({
                "side": { "kind": "player", "profileId": id },
                "glicko": { "rating": 1000.0, "deviation": 350.0, "volatility": 0.06 },
            })
        };
        let game = json!({
            "call": "rateGame",
            "game": {
                "standings": [], "sides": [side("a"), side("b")], "winnerSide": 0, "reason": "hero-death",
                "season": planned["season"]["season"], "ladder": "constructed", "nowMs": 1_700_000_000_000_i64,
            },
        });
        let rated: Value = serde_json::from_str(&ranked(&game.to_string()).unwrap()).unwrap();
        let after = &rated["game"]["sides"];
        assert!(after[0]["after"]["rating"].as_f64().unwrap() > 1000.0);
        assert!(after[1]["after"]["rating"].as_f64().unwrap() < 1000.0);
        assert_eq!(rated["game"]["ranks"][0]["games"], 1);
        assert_eq!(rated["game"]["ranks"][1]["losses"], 1);
    }

    #[test]
    fn ranked_body_refuses_a_call_that_does_not_parse() {
        for call in ["", "{}", r#"{"call":"nope"}"#, r#"{"call":"rateGame"}"#] {
            let error = ranked(call).unwrap_err();
            assert!(error.starts_with("ranked: the call"), "{call:?}: {error}");
        }
    }
}

#[cfg(test)]
mod economy_body_tests {
    use super::*;

    fn records(held: i64) -> Value {
        json!({
            "held": held, "owned": {}, "cosmetics": { "cards": [], "account": [] },
            "counters": {
                "pity": { "epic": 0, "legendary": 0, "mythic": 0 },
                "cardBar": 0, "cosmeticBar": 0, "cosmeticCycle": 0, "chaseShard": 0,
            },
        })
    }

    /// A pack not held is a refusal, not an error.
    #[test]
    fn economy_body_answers_an_opening_and_a_refusal() {
        let call =
            json!({ "call": "openCardPack", "records": records(1), "pack": "global", "seed": "s", "now": 1 });
        let opened: Value = serde_json::from_str(&economy(&call.to_string()).unwrap()).unwrap();
        assert_eq!(opened["opened"]["slots"].as_array().map(Vec::len), Some(5));
        assert_eq!(opened["opened"]["grants"][0]["kind"], "inventory");
        assert_eq!(opened["opened"]["grants"][0]["delta"], -1);
        assert_eq!(
            economy(&call.to_string()).unwrap(),
            economy(&call.to_string()).unwrap()
        );
        let call = json!({ "call": "openCosmeticPack", "records": records(0), "seed": "s", "now": 1 });
        let refused: Value = serde_json::from_str(&economy(&call.to_string()).unwrap()).unwrap();
        assert_eq!(refused["refused"]["reason"], "no_pack_held");
    }

    #[test]
    fn economy_body_refuses_a_call_that_does_not_parse() {
        for call in ["", "{}", r#"{"call":"nope"}"#, r#"{"call":"fillBar"}"#] {
            let error = economy(call).unwrap_err();
            assert!(error.starts_with("economy: the call"), "{call:?}: {error}");
        }
    }
}

#[cfg(test)]
mod search_clock_tests {
    use std::cell::Cell;

    use super::*;

    thread_local! {
        static NOW: Cell<f64> = const { Cell::new(0.0) };
    }

    fn fake_now() -> f64 {
        NOW.with(Cell::get)
    }

    fn at(ms: f64) {
        NOW.with(|now| now.set(ms));
    }

    fn never_read() -> f64 {
        unreachable!("no deadline, no clock")
    }

    /// R3498000: the wrap-up falls `AI_WRAP_UP_SHARE` of the way from the call's start to its deadline; only
    /// it fires between the two, both past the deadline. No deadline reads no clock.
    #[test]
    fn r3498000_a_search_clock_wraps_up_at_its_share_of_the_time_left_and_stops_at_the_deadline() {
        at(1000.0);
        let clock = SearchClock::begin(4000.0, fake_now).expect("a deadline is a clock");
        let wrap_at = 1000.0 + jackioh_ai::wrap_up_after_ms(3000) as f64;
        assert!(wrap_at > 1000.0 && wrap_at < 4000.0, "{wrap_at}");

        at(wrap_at - 1.0);
        assert!(!clock.wrap_up() && !clock.should_stop());
        at(wrap_at);
        assert!(clock.wrap_up() && !clock.should_stop());
        at(4000.0);
        assert!(clock.wrap_up() && clock.should_stop());

        let stop = || clock.should_stop();
        let wrap = || clock.wrap_up();
        let (should_stop, wrap_up) = clocked(Some(&clock), &stop, &wrap);
        assert!(should_stop.is_some() && wrap_up.is_some());
        let (should_stop, wrap_up) = clocked(None, &stop, &wrap);
        assert!(should_stop.is_none() && wrap_up.is_none());

        assert!(SearchClock::begin(0.0, never_read).is_none());
        assert!(SearchClock::begin(-1.0, never_read).is_none());
    }
}

#[cfg(test)]
mod ai_competence_tests {
    use super::*;

    /// R6823000: the module answers the AI crate's figure as serde writes it, `null` for none.
    #[test]
    fn r6823000_ai_competence_answers_the_ai_crates_figure() {
        jackioh_cards::register_all();
        let vanilla: Value = serde_json::from_str(&ai_competence("core-008").unwrap()).unwrap();
        assert_eq!(
            vanilla,
            json!({ "percent": 100, "level": "Simple", "levelPenalty": 0, "sweep": "clear", "sweepPenalty": 0 })
        );
        assert_eq!(ai_competence("no-such-card").unwrap(), "null");
    }
}

/// What the bodies' tests below share: a game from two random human decks, and one played on by §10.7's
/// random policy.
#[cfg(test)]
mod body_fixtures {
    use super::*;

    /// The most policy steps `played` takes before it gives up.
    const MAX_STEPS: usize = 600;

    /// R258: a human's random deck from `rng_seed`, as `assault_day_deck` deals one.
    pub fn deck(rng_seed: &str) -> Vec<String> {
        jackioh_cards::register_all();
        jackioh_ai::build_ai_deck(&mut Rng::new(rng_seed, 0), DECK_SIZE, &day_deck_options())
    }

    pub fn setup(seed: &str) -> CreateGameArgs {
        serde_json::from_value(json!({ "seed": seed, "decks": [deck("deck-a"), deck("deck-b")] })).unwrap()
    }

    /// The game `seed` at its mulligan, `begin_game` run.
    pub fn begun(seed: &str) -> GameState {
        engine::begin_game(&engine::create_game(&setup(seed))).state
    }

    /// The game from `begun(seed)` with each seat to act playing §10.7's random policy, up to the first
    /// state `stop` answers for (given the actions accepted so far).
    pub fn played<T>(seed: &str, mut stop: impl FnMut(&GameState, &[Action]) -> Option<T>) -> T {
        let mut state = begun(seed);
        let mut log: Vec<Action> = Vec::new();
        let mut rng = Rng::new(&format!("{seed}-policy"), 0);
        for step in 0..MAX_STEPS {
            if let Some(found) = stop(&state, &log) {
                return found;
            }
            let seat = engine::seat_to_act(&state).expect("a seat owes an action");
            let body = jackioh_ai::random_action(&state, seat, &mut rng).expect("the policy acts");
            let action = Action::new(body, seat, format!("n{step}"));
            let result = engine::reduce(&state, &action);
            assert!(result.error.is_none(), "{:?}", result.error);
            state = result.state;
            log.push(action);
        }
        panic!("{seed}: no state in {MAX_STEPS} policy steps was the one asked for");
    }

    /// p1's own main phase, nothing open.
    pub fn own_main(state: &GameState) -> bool {
        state.active == PlayerId::P1
            && state.phase == engine::Phase::Main
            && state.pending.is_none()
            && state.result.is_none()
    }

    pub fn never_read() -> f64 {
        unreachable!("no deadline, no clock")
    }
}

#[cfg(test)]
mod engine_read_body_tests {
    use super::body_fixtures::{begun, own_main, played, setup};
    use super::*;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    /// SURFACE §6.1: each read answers the engine's own, as serde writes it, for either seat.
    #[test]
    fn engine_reads_answer_the_engines_own() {
        let state = played("reads", |state, _| own_main(state).then(|| state.clone()));
        let text = to_json(&state).unwrap();
        for (seat, name) in [(P1, "p1"), (P2, "p2")] {
            assert_eq!(
                legal_actions(&text, name),
                to_json(&engine::legal_actions(&state, seat))
            );
            assert_eq!(view_for(&text, name), to_json(&engine::view_for(&state, seat)));
            assert_eq!(
                seat_played_by(&text, name),
                Ok(engine::seat_played_by(&state, seat).as_str().to_string())
            );
        }
        assert!(!engine::legal_actions(&state, P1).is_empty());
        assert_eq!(seat_to_act(&text), Ok("p1".to_owned()));
        assert_eq!(hash_state(&text), Ok(engine::hash_state(&state)));
        assert!(legal_actions(&text, "p3").is_err());
    }

    /// R417, R508: the board a seat takes away, as the engine answers it.
    #[test]
    fn r417_last_board_for_answers_the_engines_board() {
        let state = played("last-board", |state, _| own_main(state).then(|| state.clone()));
        let text = to_json(&state).unwrap();
        assert_eq!(
            last_board_for(&text, "p1"),
            to_json(&engine::last_board_for(&state, P1))
        );
    }

    #[test]
    fn find_instance_answers_the_engines_instance_or_null() {
        let state = begun("find");
        let text = to_json(&state).unwrap();
        let value: Value = serde_json::from_str(&text).unwrap();
        let id = value["players"]["p1"]["hand"][0]["id"]
            .as_str()
            .expect("p1 holds a card")
            .to_owned();
        let found = find_instance(&text, &id);
        assert_eq!(found, to_json(&engine::find_instance(&state, &id)));
        assert_ne!(found.as_deref(), Ok("null"));
        assert_eq!(find_instance(&text, "no-such-card"), Ok("null".to_owned()));
    }

    /// R3100000: the forecast of the attacks a seat may declare, as the engine answers it.
    #[test]
    fn r3100000_combat_forecast_answers_the_engines_forecast() {
        let state = played("forecast", |state, _| {
            let attacks = !engine::combat_forecast(state, P1).attacks.is_empty();
            (own_main(state) && attacks).then(|| state.clone())
        });
        let text = to_json(&state).unwrap();
        assert_eq!(
            combat_forecast(&text, "p1"),
            to_json(&engine::combat_forecast(&state, P1))
        );
    }

    /// R1341: the emote hand a seat is dealt for a seed, as the server deals it.
    #[test]
    fn r1341_deal_emote_hand_answers_the_engines_hand() {
        assert_eq!(
            deal_emote_hand("emotes", "p2"),
            to_json(&engine::deal_emote_hand("emotes", P2))
        );
        assert!(deal_emote_hand("emotes", "p3").is_err());
    }

    /// The accepted actions `played` took to p1's second main phase, and one refused among them.
    fn logged(seed: &str) -> (CreateGameArgs, Vec<Action>) {
        let mut mains = 0;
        let mut log = played(seed, |state, log| {
            mains += usize::from(own_main(state));
            (mains > 1).then(|| log.to_vec())
        });
        let refused = json!({ "type": "play", "instanceId": "no-such-card", "playerId": "p1", "nonce": "x" });
        log.push(serde_json::from_value(refused).unwrap());
        (setup(seed), log)
    }

    fn fold_args(setup: &CreateGameArgs, log: &[Action]) -> String {
        let mut args = serde_json::to_value(setup).unwrap();
        args["log"] = serde_json::to_value(log).unwrap();
        args.to_string()
    }

    /// SURFACE §5.2: a log folds to the engine's state and refusals.
    #[test]
    fn fold_answers_the_engines_fold() {
        let (setup, log) = logged("fold");
        let args = fold_args(&setup, &log);
        let input: FoldArgs = serde_json::from_str(&args).unwrap();
        let folded = engine::fold(&input);
        assert_eq!(folded.errors.len(), 1, "{:?}", folded.errors);
        assert_eq!(fold(&args), to_json(&folded));
    }

    /// R768: a replay opens on this build's catalog as the engine opens it, and its pages are the engine's.
    #[test]
    fn r768_replay_open_and_replay_page_answer_the_engines_own() {
        let (setup, log) = logged("replay");
        let args = fold_args(&setup, &log);
        let input: FoldArgs = serde_json::from_str(&args).unwrap();
        let build = jackioh_cards::catalog_version();
        let record = ReplayRecord {
            catalog_version: build.to_owned(),
            final_hash: engine::hash_state(&engine::fold(&input).state),
        };
        let opened = engine::replay_open(&input, &record, build);
        assert_eq!(replay_open(&args, &to_json(&record).unwrap()), to_json(&opened));
        let engine::ReplayOpen::Ready { checkpoints, .. } = opened else {
            panic!("the recorded hash is the fold's: {opened:?}");
        };
        let text = to_json(&checkpoints).unwrap();
        assert_eq!(
            replay_page(&text, "p2", 1, 3),
            to_json(&engine::replay_page(&checkpoints, P2, 1, 3))
        );
        assert!(replay_page(&text, "p3", 1, 3).is_err());
    }
}

#[cfg(test)]
mod ai_body_tests {
    use super::body_fixtures::{begun, never_read, own_main, played};
    use super::*;

    const P1: PlayerId = PlayerId::P1;

    /// R187, R188: p1 owes an action in its own main phase, p2 none.
    #[test]
    fn r187_ai_to_act_answers_whether_the_seat_owes_an_action() {
        let state = played("to-act", |state, _| own_main(state).then(|| state.clone()));
        let text = to_json(&state).unwrap();
        assert_eq!(ai_to_act(&text, "p1"), Ok(true));
        assert_eq!(ai_to_act(&text, "p2"), Ok(false));
        assert!(ai_to_act(&text, "p3").is_err());
    }

    /// SURFACE §9: with no deadline the decision is the AI's own for the stream and budget, and the cursor
    /// it stopped at comes back.
    #[test]
    fn ai_decide_answers_the_ais_decision_and_cursor() {
        let state = begun("decide");
        let text = to_json(&state).unwrap();
        let mut options = jackioh_ai::AiOptions {
            rng: Rng::new("decide-ai", 2),
            budget: jackioh_ai::AI_BUDGET,
            should_stop: None,
            wrap_up: None,
        };
        let decision = jackioh_ai::decide(&state, P1, &mut options);
        assert!(decision.is_some());
        let expected = to_json(&json!({ "decision": decision, "rngCursor": options.rng.cursor() }));
        let request = r#"{ "rngSeed": "decide-ai", "rngCursor": 2 }"#;
        assert_eq!(ai_decide(&text, "p1", request, 0.0, never_read), expected);
    }

    /// p1's own main phase with p2's hero at 1 health, where `jackioh_ai::lethal_hint` finds a sure win.
    fn lethal() -> GameState {
        played("lethal", |state, _| {
            if !own_main(state) {
                return None;
            }
            let mut edited = state.clone();
            edited.players.p2.hero.health = 1;
            edited.players.p2.hero.armor = 0;
            jackioh_ai::lethal_hint(&edited, P1, None).then_some(edited)
        })
    }

    fn at_zero() -> f64 {
        0.0
    }

    fn at_five() -> f64 {
        5.0
    }

    fn past_the_deadline() -> f64 {
        2_000.0
    }

    /// R2102000: the hint is the AI's own; a deadline still ahead lights it, one passed lights nothing, and
    /// no deadline (`<= 0`) reads no clock.
    #[test]
    fn r2102000_lethal_hint_answers_the_ais_hint_until_its_deadline() {
        let state = lethal();
        let text = to_json(&state).unwrap();
        assert_eq!(lethal_hint(&text, "p1", 0.0, at_five), Ok(true));
        assert_eq!(lethal_hint(&text, "p1", -1.0, at_five), Ok(true));
        assert_eq!(lethal_hint(&text, "p1", 1_000.0, at_zero), Ok(true));
        assert_eq!(lethal_hint(&text, "p1", 1_000.0, past_the_deadline), Ok(false));
        assert_eq!(lethal_hint(&text, "p2", 0.0, at_five), Ok(false));
        assert!(lethal_hint(&text, "p3", 0.0, at_five).is_err());
        let calm = begun("lethal");
        assert!(!jackioh_ai::lethal_hint(&calm, P1, None));
        assert_eq!(
            lethal_hint(&to_json(&calm).unwrap(), "p1", 0.0, at_five),
            Ok(false)
        );
    }

    /// SPEC §10.7: the random policy's step from `(seed, cursor)`; a cursor that is not a whole `u32` is
    /// refused.
    #[test]
    fn choose_action_answers_the_policys_step_and_refuses_a_cursor_not_whole() {
        let state = played("policy", |state, _| own_main(state).then(|| state.clone()));
        let text = to_json(&state).unwrap();
        let mut rng = Rng::new("chosen", 3);
        let action = jackioh_ai::random_action(&state, P1, &mut rng);
        assert!(action.is_some());
        assert_eq!(
            choose_action(&text, "p1", "chosen", 3.0),
            to_json(&json!({ "action": action, "rngCursor": rng.cursor() }))
        );
        let refused = Err("chooseAction: the cursor must be a whole number".to_owned());
        for cursor in [1.5, -1.0, f64::from(u32::MAX) + 1.0, f64::NAN] {
            assert_eq!(choose_action(&text, "p1", "chosen", cursor), refused, "{cursor}");
        }
    }

    /// R258, IA5: the day's deck is a human's: no shadow ban and no gated set, whatever the AI's own defaults
    /// (`SHADOW_BAN_IDS`, `AI_DECK_GATED_SETS`) come to hold. Both are empty today, so the deck alone cannot
    /// tell `Some(vec![])` from the default; the options can.
    #[test]
    fn r258_the_day_deck_is_drawn_with_no_ban_and_no_gate() {
        let options = day_deck_options();
        assert_eq!(options.banned, Some(Vec::new()));
        assert_eq!(options.gated_sets, Some(Vec::new()));
        assert_eq!(
            options,
            jackioh_ai::AiDeckOptions {
                banned: Some(Vec::new()),
                gated_sets: Some(Vec::new()),
                ..Default::default()
            }
        );
        jackioh_cards::register_all();
        let seed = format!("{}-deck", jackioh_run::assault_day_seed("2026-11-23").unwrap());
        let deck = jackioh_ai::build_ai_deck(&mut Rng::new(&seed, 0), DECK_SIZE, &options);
        assert_eq!(assault_day_deck("\"2026-11-23\""), to_json(&deck));
    }
}

#[cfg(test)]
mod table_body_tests {
    use super::*;

    fn recipe() -> Value {
        json!({
            "cost": 2, "type": "Unit", "adjective": "Tiny", "noun": "Pal", "attack": 1, "health": 2,
            "keywords": [], "echo": 0, "hats": [],
        })
    }

    /// R880: the engine's verdict on a recipe at a whole cost; any other cost is refused.
    #[test]
    fn r880_craft_preview_answers_the_engines_verdict_and_refuses_a_cost_not_whole() {
        let parsed: CraftRecipe = serde_json::from_value(recipe()).unwrap();
        let text = recipe().to_string();
        assert_eq!(
            craft_preview(&text, 2.0, "{}"),
            to_json(&engine::subsystems::craft::craft_preview_for(
                &parsed, 2, None, None
            ))
        );
        assert!(craft_preview(&text, f64::from(i32::MAX), "{}").is_ok());
        let refused = Err("craftPreview: the cost must be a whole number".to_owned());
        for cost in [-1.0, 2.5, f64::from(i32::MAX) + 1.0, f64::NAN] {
            assert_eq!(craft_preview(&text, cost, "{}"), refused, "{cost}");
        }
    }

    /// The Call to Chaos tables and the Heroic Powers, in the engine's order.
    #[test]
    fn engine_tables_answer_the_engines_tables() {
        use jackioh_engine::subsystems::{
            call_to_chaos, call_to_chaos_meditative, call_to_chaos_plus, hero_power,
        };

        let tables: Value = serde_json::from_str(&engine_tables().unwrap()).unwrap();
        let labels = |key: &str| -> Vec<String> {
            tables[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|effect| effect["label"].as_str().unwrap().to_owned())
                .collect()
        };
        let own = |table: &[&str]| -> Vec<String> { table.iter().map(|label| (*label).to_owned()).collect() };
        let chaos: Vec<&str> = call_to_chaos::CHAOS_EFFECTS.iter().map(|e| e.label).collect();
        let plus: Vec<&str> = call_to_chaos_plus::CHAOS_PLUS_EFFECTS
            .iter()
            .map(|e| e.label)
            .collect();
        let med: Vec<&str> = call_to_chaos_meditative::CHAOS_MED_EFFECTS
            .iter()
            .map(|e| e.label)
            .collect();
        assert_eq!(labels("chaosEffects"), own(&chaos));
        assert_eq!(labels("chaosPlusEffects"), own(&plus));
        assert_eq!(labels("chaosMedEffects"), own(&med));
        let names: Vec<Value> = hero_power::HERO_POWERS
            .iter()
            .map(|power| json!(power.name))
            .collect();
        assert!(!names.is_empty());
        assert_eq!(tables["heroPowerNames"], Value::Array(names));
        let first = &hero_power::HERO_POWERS[0];
        assert_eq!(tables["heroPowers"][0]["name"], json!(first.name));
        assert_eq!(tables["heroPowers"][0]["title"], json!(first.title));
    }
}

#[cfg(test)]
mod validator_body_tests {
    use super::*;
    use jackioh_engine::validator;

    fn draft(cards: &[&str], deckable: &[&str], portrait_known: Option<bool>) -> String {
        let mut request = json!({
            "name": "My deck", "cards": cards, "deckable": deckable, "nameMaxLength": 24,
        });
        if let Some(known) = portrait_known {
            request["portrait"] = json!("hero-x");
            request["portraitKnown"] = json!(known);
        }
        request.to_string()
    }

    fn checked(
        cards: &[&str],
        deckable: &[&str],
        portrait_known: Option<bool>,
    ) -> Vec<validator::DraftIssue> {
        let is_deckable = |card_id: &str| deckable.contains(&card_id);
        let is_portrait = move |_: &str| portrait_known.unwrap_or(true);
        validator::check_deck_draft(&validator::DeckDraftInput {
            name: "My deck".to_owned(),
            cards: cards.iter().map(|id| (*id).to_owned()).collect(),
            is_deckable: &is_deckable,
            portrait: portrait_known.map(|_| "hero-x".to_owned()),
            is_portrait: portrait_known.map(|_| &is_portrait as &dyn Fn(&str) -> bool),
            name_max_length: 24,
        })
    }

    /// SPEC §9.4: `checkDeckDraft` answers the validator's issues for the page's deckable ids and portrait.
    #[test]
    fn check_deck_draft_answers_the_validators_issues() {
        let cards = ["core-001", "core-002"];
        let issues = checked(&cards, &["core-001"], None);
        let named = |id: &str| issues.iter().any(|issue| issue.message.contains(id));
        assert!(named("core-002") && !named("core-001"), "{issues:?}");
        assert_eq!(
            validator("checkDeckDraft", &draft(&cards, &["core-001"], None)),
            to_json(&issues)
        );
        for known in [true, false] {
            assert_eq!(
                validator("checkDeckDraft", &draft(&cards, &cards, Some(known))),
                to_json(&checked(&cards, &cards, Some(known)))
            );
        }
        assert_ne!(
            checked(&cards, &cards, Some(true)),
            checked(&cards, &cards, Some(false))
        );
    }

    #[test]
    fn validator_answers_the_named_call_and_refuses_another() {
        assert_eq!(
            validator("normalizeName", "\"  My   Deck \""),
            to_json(&validator::normalize_name("  My   Deck "))
        );
        assert_eq!(
            validator("trioConflicts", "[]"),
            to_json(&validator::trio_conflicts(&[]))
        );
        assert_eq!(
            validator("noSuchCall", "{}"),
            Err("validator: no such call \"noSuchCall\"".to_owned())
        );
    }
}

#[cfg(test)]
mod host_body_tests {
    use super::body_fixtures::{begun, never_read};
    use super::*;
    use jackioh_engine::PerPlayer;
    use jackioh_shared::host::boundary::{DecideCall, HostAnswer, HostCall};
    use jackioh_shared::host::{BotSeat, DecideRequest, DuelEvent, DuelHost, DuelOutput, DuelSetup};

    const NOW: i64 = 1_800_000_000_000;

    /// A ranked match whose p2 is a ladder bot, at its mulligan.
    fn duel_setup() -> DuelSetup {
        DuelSetup {
            match_id: "match".to_owned(),
            seed: "seed-boundary".to_owned(),
            created_at: NOW,
            game: begun("host"),
            ranked: true,
            series_game: false,
            finished: false,
            next_seq: 1,
            acked: Vec::new(),
            clocks: jackioh_shared::host::clock::initial_clocks(NOW),
            bots: PerPlayer::new(
                None,
                Some(BotSeat {
                    strength: 0,
                    speed: 1.0,
                    persona: jackioh_shared::config::PersonaName::Balanced,
                    hidden: true,
                }),
            ),
            bot_moved_turn: PerPlayer::new(None, None),
        }
    }

    /// #3101: one call of the match host machine answers what the machine answers.
    #[test]
    fn host_answers_the_machines_answer() {
        let call = json!({ "call": "newDuel", "setup": duel_setup(), "now": NOW }).to_string();
        let parsed: HostCall = serde_json::from_str(&call).unwrap();
        let answer = jackioh_shared::host::boundary::apply(parsed);
        assert!(matches!(answer, HostAnswer::Stepped { .. }));
        assert_eq!(host(&call), to_json(&answer));
        assert!(host("{}").is_err());
    }

    /// #3103: one call of the ladder bots' decisions answers what the function it names answers.
    #[test]
    fn bots_answers_the_named_decision() {
        let call = r#"{ "call": "poolTarget", "weekly": 3 }"#;
        let parsed = serde_json::from_str(call).unwrap();
        assert_eq!(
            bots(call),
            to_json(&jackioh_shared::bots::boundary::apply(parsed))
        );
        assert!(bots("{}").is_err());
    }

    /// #3103: the move a bot owes, as the machine's `decide` makes it; a home no bot plays is refused.
    #[test]
    fn bot_decide_answers_the_bots_choice_and_refuses_a_seat_no_bot_plays() {
        jackioh_cards::register_all();
        let (mut duel, _) = DuelHost::new(duel_setup(), NOW);
        let request: DecideRequest = duel
            .step(DuelEvent::Arm, NOW)
            .into_iter()
            .find_map(|output| match output {
                DuelOutput::Decide { request } => Some(request),
                _ => None,
            })
            .expect("the bot owes its mulligan");
        let call = DecideCall {
            host: Box::new(duel),
            request,
        };
        let choice = jackioh_shared::host::boundary::decide(&call, None, None).expect("a bot plays at p2");
        let text = to_json(&call).unwrap();
        assert_eq!(bot_decide(&text, 0.0, never_read), to_json(&choice));
        let nobody = DecideCall {
            request: DecideRequest {
                home: PlayerId::P1,
                ..call.request.clone()
            },
            ..call
        };
        assert_eq!(
            bot_decide(&to_json(&nobody).unwrap(), 0.0, never_read),
            Err("botDecide: no bot plays at p1 in this host".to_owned())
        );
    }
}

/// R1420: without the `preview` feature the module previews no set, and an empty list is no preview.
#[cfg(test)]
#[cfg(not(feature = "preview"))]
mod preview_stub_tests {
    use super::*;

    #[test]
    fn r1420_preview_sets_refuses_a_set_without_the_preview_feature() {
        assert_eq!(preview_sets("[]"), Ok(()));
        assert_eq!(
            preview_sets("[\"Meditative\"]"),
            Err(
                "previewSets: this module was built without the `preview` feature, so it previews no set (R1420)"
                    .to_owned()
            )
        );
        assert!(preview_sets("[\"no-such-set\"]").is_err());
    }
}

/// #936: without the `duos` feature each Duos body answers its reason.
#[cfg(test)]
#[cfg(not(feature = "duos"))]
mod duos_stub_tests {
    use super::*;

    fn absent(what: &str) -> Result<String, String> {
        Err(format!(
            "{what}: this module was built without the `duos` feature, which only development builds turn on (/dev/duos)"
        ))
    }

    #[test]
    fn duos_bodies_answer_the_reason_without_the_duos_feature() {
        assert_eq!(duos_create("{}"), absent("duosCreate"));
        assert_eq!(duos_begin("{}"), absent("duosBegin"));
        assert_eq!(duos_reduce("{}", "{}"), absent("duosReduce"));
        assert_eq!(duos_legal_actions("{}", "a1"), absent("duosLegalActions"));
        assert_eq!(duos_view_for("{}", "a1"), absent("duosViewFor"));
    }
}

/// #936: the real Duos bodies, which `cargo test --workspace` builds (crates/wasm's dev-dependency turns
/// `duos` on) and `cargo test -p jackioh-wasm-core --features duos` too.
#[cfg(test)]
#[cfg(feature = "duos")]
mod duos_body_tests {
    use super::body_fixtures::deck;
    use super::*;
    use jackioh_engine::duos as duos_engine;
    use jackioh_engine::wire::{DuosCreateOptions, DuosSeat};

    fn options(handicaps: Value, a2_size: usize) -> Value {
        let mut a2 = deck("duos-a2");
        a2.truncate(a2_size);
        json!({
            "seed": "duos",
            "decks": { "a1": deck("duos-a1"), "a2": a2, "b1": deck("duos-b1"), "b2": deck("duos-b2") },
            "handicaps": handicaps,
        })
    }

    fn created() -> (duos_engine::DuosState, String) {
        let options: DuosCreateOptions =
            serde_json::from_value(options(json!({}), DECK_SIZE as usize)).unwrap();
        let state = duos_engine::duos_create(&options);
        let text = to_json(&state).unwrap();
        (state, text)
    }

    /// S4, R180, R184: a good setup answers the engine's state; each seat's deck is held to its own
    /// handicap's size, a bad handicap refused first, with the engine's messages.
    #[test]
    fn duos_create_checks_each_seats_handicap_and_deck_then_answers_the_engines_state() {
        let good = options(json!({}), DECK_SIZE as usize);
        let parsed: DuosCreateOptions = serde_json::from_value(good.clone()).unwrap();
        assert_eq!(
            duos_create(&good.to_string()),
            to_json(&duos_engine::duos_create(&parsed))
        );

        let short = DECK_SIZE as usize - 5;
        let handicap = |deck_size: usize| {
            let mut handicap = serde_json::to_value(engine::config::HUMAN_HANDICAP).unwrap();
            handicap["deckSize"] = json!(deck_size);
            handicap
        };
        let small = options(json!({ "a2": handicap(short) }), short);
        let parsed: DuosCreateOptions = serde_json::from_value(small.clone()).unwrap();
        assert_eq!(
            duos_create(&small.to_string()),
            to_json(&duos_engine::duos_create(&parsed))
        );

        let unheld = options(json!({}), short);
        let parsed: DuosCreateOptions = serde_json::from_value(unheld.clone()).unwrap();
        let refusal = engine::validate_deck(&parsed.decks.a2, engine::registered_catalog(), "a2", DECK_SIZE)
            .expect_err("a deck five cards short");
        assert_eq!(duos_create(&unheld.to_string()), Err(refusal.to_string()));

        let mut bad = handicap(DECK_SIZE as usize);
        bad["manaBonus"] = json!(-1);
        let refusal = engine::validate_handicap(&serde_json::from_value(bad.clone()).unwrap(), "b2")
            .expect_err("a negative mana bonus");
        let refused = options(json!({ "b2": bad }), short);
        assert_eq!(duos_create(&refused.to_string()), Err(refusal.to_string()));
        assert!(duos_create("{}").is_err());
    }

    /// S8: begin, reduce, legal actions and views answer the engine's, the state bare or enveloped; an
    /// illegal action is refused in `error`, never thrown.
    #[test]
    fn duos_bodies_answer_the_engines_results() {
        let (state, text) = created();
        let begun = duos_engine::duos_begin(&state);
        assert_eq!(duos_begin(&text), to_json(&begun));
        assert_eq!(duos_begin(&format!("[\"\u{a0}\",{text}]")), to_json(&begun));
        assert!(duos_begin("{}").is_err());

        let state = begun.state;
        let text = to_json(&state).unwrap();
        for (seat, name) in [(DuosSeat::A1, "a1"), (DuosSeat::B2, "b2")] {
            assert_eq!(
                duos_legal_actions(&text, name),
                to_json(&duos_engine::duos_legal_actions(&state, seat))
            );
            assert_eq!(
                duos_view_for(&text, name),
                to_json(&duos_engine::duos_view_for(&state, seat))
            );
        }
        assert_ne!(duos_view_for(&text, "a1"), duos_view_for(&text, "b2"));
        let seat_refusal = Err(DuosSeat::from_str("p1").unwrap_err().to_string());
        assert_eq!(duos_legal_actions(&text, "p1"), seat_refusal);
        assert_eq!(duos_view_for(&text, "p1"), seat_refusal);

        let body = duos_engine::duos_legal_actions(&state, DuosSeat::A1)
            .into_iter()
            .next()
            .expect("a1 owes its mulligan");
        let legal = json!({ "seat": "a1", "nonce": "n1", "body": body });
        let result = duos_engine::duos_reduce(&state, &serde_json::from_value(legal.clone()).unwrap());
        assert!(result.error.is_none());
        assert_eq!(duos_reduce(&text, &legal.to_string()), to_json(&result));

        let illegal =
            json!({ "seat": "a1", "nonce": "n2", "body": { "kind": "duel", "body": { "type": "endTurn" } } });
        let result = duos_engine::duos_reduce(&state, &serde_json::from_value(illegal.clone()).unwrap());
        assert!(result.error.is_some());
        assert_eq!(duos_reduce(&text, &illegal.to_string()), to_json(&result));
        assert!(duos_reduce(&text, "{}").is_err());
    }
}
