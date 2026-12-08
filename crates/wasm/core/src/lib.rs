//! `jackioh-wasm-core`: the bodies the two wrappers bind (#1505, #3093). JSON strings in and out,
//! nothing else crosses: the state is the `GameState` JSON object, which the client keeps behind its
//! opaque `EngineState` brand (CLAUDE.md rule 7) and hands back on every call. `crates/wasm` wraps each
//! body for wasm-bindgen and `crates/wasm/c` for C on a plain `wasm32-unknown-unknown` link; the exports
//! stay identical.
//!
//! The state cache: the client hands the same state over and over, so the bodies keep the few states
//! they parsed or produced last (`STATE_CACHE`), each under its exact JSON text. A text that differs by
//! one byte is parsed, so the answer never depends on the cache.
//!
//! Errors are `String`s, each module's own failure. The clock is the caller's (`ai_decide` takes
//! `now_ms`), so this crate reads no clock (CLAUDE.md rule 4, SURFACE §3).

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

/// Parses one JSON argument, naming the binding and the argument when it does not parse.
pub fn parse<T: DeserializeOwned>(what: &str, text: &str) -> Result<T, String> {
    serde_json::from_str(text).map_err(|error| format!("{what}: {error}"))
}

/// The JSON text of a result.
pub fn to_json<T: Serialize + ?Sized>(value: &T) -> Result<String, String> {
    serde_json::to_string(value).map_err(|error| format!("could not serialize the result: {error}"))
}

/// `{ <key>: value }` for what the call made, `{ error }` for its refusal.
fn outcome<T: Serialize, E: Serialize>(key: &str, result: Result<T, E>) -> Result<String, String> {
    match result {
        Ok(value) => to_json(&json!({ key: value })),
        Err(refusal) => to_json(&json!({ "error": refusal })),
    }
}

/// `"p1"` or `"p2"`; anything else is refused with `PlayerId`'s own message.
pub fn player(text: &str) -> Result<PlayerId, String> {
    PlayerId::from_str(text).map_err(|error| error.to_string())
}

/// How many states the bindings keep, by their JSON text: the state a call is asked about, the one
/// `reduce` returned from it, and a little room for a caller that keeps two games (the hotseat's replay
/// check, a test's two cores).
const STATE_CACHE: usize = 4;

thread_local! {
    /// Most recently used first. WebAssembly runs one thread; `thread_local!` is how a module keeps
    /// data between calls without a `static mut`.
    static STATES: RefCell<Vec<(String, Rc<GameState>)>> = const { RefCell::new(Vec::new()) };
}

/// The state cached under exactly this text, moved to the front, if one is.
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

/// `a == b`, eight bytes at a time: WebAssembly's `memcmp` (compiler-builtins) goes byte by byte, and
/// the text a call is matched against is the whole ~80 KB state.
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

/// Keep `state` under `text`, dropping the least recently used state past `STATE_CACHE`.
fn remember(text: String, state: Rc<GameState>) {
    STATES.with(|states| {
        let mut states = states.borrow_mut();
        states.retain(|(known, _)| *known != text);
        states.insert(0, (text, state));
        states.truncate(STATE_CACHE);
    });
}

/// How `apps/web/src/wasm/index.ts` wraps a state's JSON, `["\u{a0}",<state>]`: wasm-bindgen's glue copies
/// a string with a per-character JavaScript loop up to its first non-ASCII character, so the no-break
/// space moves nearly all of the state onto `TextEncoder.encodeInto`; for emscripten it is only the shape
/// both modules share. A state's JSON is an object, so the plain text never looks like this.
const STATE_ENVELOPE: (&str, &str) = ("[\"\u{a0}\",", "]");

/// A state argument's JSON, out of its envelope when it came in one.
fn unwrapped(state_json: &str) -> &str {
    let (head, tail) = STATE_ENVELOPE;
    state_json
        .strip_prefix(head)
        .and_then(|rest| rest.strip_suffix(tail))
        .unwrap_or(state_json)
}

/// The state a JSON argument holds: the cached one with this very text, else parsed (and cached).
fn state_of(what: &str, state_json: &str) -> Result<Rc<GameState>, String> {
    let state_json = unwrapped(state_json);
    if let Some(state) = cached_state(state_json) {
        return Ok(state);
    }
    let state: Rc<GameState> = Rc::new(parse(&format!("{what}: the state"), state_json)?);
    remember(state_json.to_owned(), Rc::clone(&state));
    Ok(state)
}

/// A state the bindings return: its JSON text, with the state cached under it.
fn returned_state(state: GameState) -> Result<String, String> {
    let text = to_json(&state)?;
    remember(text.clone(), Rc::new(state));
    Ok(text)
}

/// `ReduceResult`'s JSON, `{"state":…,"events":[…]}` plus `"error"` on a refusal, exactly as serde writes
/// the struct (`error` is skipped when absent), with the new state cached under its own text.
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

// The setup check `create_game`, `fold` and `replay_open` run before the engine sees a setup

/// The setup checks, run before the engine is called: `create_game` panics on a bad setup (SURFACE §6.1),
/// and a panic in WebAssembly is a trap the page cannot catch. R180's handicaps come first, then each
/// deck against its seat's size (R184): the engine's own `validate_setup`, whose messages cross verbatim,
/// and a recorded game's decks are held to the size it was made under. The kind is `create_game`'s `New`
/// or a fold's `Recorded` (R1705003).
fn check_decks(args: &CreateGameArgs, kind: SetupKind) -> Result<(), String> {
    let catalog: &CardDefs = match &args.catalog {
        Some(catalog) => catalog,
        None => engine::registered_catalog(),
    };
    engine::validate_setup(args, catalog, kind).map_err(|error| error.to_string())
}

// Boot and the catalog

/// The registered catalog, `CardDefs`.
pub fn catalog() -> Result<String, String> {
    to_json(engine::registered_catalog())
}

/// The catalog version compiled in from `crates/cards/patches/patches.json` (SURFACE §11.3).
pub fn catalog_version() -> String {
    jackioh_cards::catalog_version().to_string()
}

/// R767000: the shipped versions this module carries for replays, oldest first: in the browser, those
/// from `crates/cards/build.rs`'s `BROWSER_CARRIED_FROM` on.
pub fn carried_versions() -> Result<String, String> {
    to_json(&jackioh_cards::carried_versions())
}

// The dungeon run (docs/dungeon-run.md DR14 part C)

// Every body parses its JSON arguments, calls `jackioh_run` and serializes the answer. A run-rule
// refusal is a returned value (`{ "error": … }`, or `run_check_setup`'s nullable reason), never a
// module error: only JSON that does not parse is one.

/// `RunContent`: `run_catalog_content` over the compiled-in catalog.
pub fn run_content() -> Result<String, String> {
    to_json(&jackioh_run::run_catalog_content(engine::registered_catalog()))
}

/// R3496000: `RunContent` for a catalog version: the build's own answers `run_content()`; a
/// carried version answers `run_catalog_content` over its carried shipped catalog; any other
/// version answers `null`, which the store settles as lost.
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

/// `null` when the setup may start a run, else the reason.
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

/// `{ state }` for a run started, `{ error }` for a setup the run refuses.
pub fn run_create(setup_json: &str, unlocks_json: &str, content_json: &str) -> Result<String, String> {
    let setup: RunSetup = parse("runCreate: the setup", setup_json)?;
    let unlocks: RunUnlocks = parse("runCreate: the unlocks", unlocks_json)?;
    let content: RunContent = parse("runCreate: the content", content_json)?;
    outcome("state", jackioh_run::run_create(&setup, &unlocks, &content))
}

/// `{ state }` for the run after one action, `{ error }` for an action the run refuses.
pub fn run_reduce(state_json: &str, content_json: &str, action_json: &str) -> Result<String, String> {
    let state: RunState = parse("runReduce: the state", state_json)?;
    let content: RunContent = parse("runReduce: the content", content_json)?;
    let action: RunAction = parse("runReduce: the action", action_json)?;
    outcome("state", jackioh_run::run_reduce(&state, &content, &action))
}

/// `{ state }` for a run file folded, `{ error }` naming the first refused step.
pub fn run_fold(file_json: &str, content_json: &str) -> Result<String, String> {
    let file: RunFile = parse("runFold: the file", file_json)?;
    let content: RunContent = parse("runFold: the content", content_json)?;
    outcome("state", jackioh_run::run_fold(&file, &content))
}

/// The fight being played, or `null` outside one.
pub fn run_fight_setup(state_json: &str, content_json: &str) -> Result<String, String> {
    let state: RunState = parse("runFightSetup: the state", state_json)?;
    let content: RunContent = parse("runFightSetup: the content", content_json)?;
    to_json(&jackioh_run::run_fight_setup(&state, &content))
}

/// `{ action }` for the `FightOver` a finished fight sends, `{ error }` for a game that reports none.
pub fn run_fight_report(game_json: &str, human_json: &str) -> Result<String, String> {
    let game: ReplayInput = parse("runFightReport: the game", game_json)?;
    let human: PlayerId = parse("runFightReport: the human", human_json)?;
    outcome("action", jackioh_run::run_fight_report(&game, human))
}

/// The run's score so far.
pub fn run_score(state_json: &str, content_json: &str) -> Result<String, String> {
    let state: RunState = parse("runScore: the state", state_json)?;
    let content: RunContent = parse("runScore: the content", content_json)?;
    to_json(&jackioh_run::run_score(&state, &content))
}

/// The Embers a score pays.
pub fn run_embers(score_json: &str) -> Result<String, String> {
    let score: i64 = parse("runEmbers: the score", score_json)?;
    to_json(&jackioh_run::run_embers(score))
}

/// The run's max HP, before no fight and after every artifact and blessing.
pub fn run_max_hp(state_json: &str, content_json: &str) -> Result<String, String> {
    let state: RunState = parse("runMaxHp: the state", state_json)?;
    let content: RunContent = parse("runMaxHp: the content", content_json)?;
    to_json(&jackioh_run::run_max_hp(&state, &content))
}

/// What a shop's services cost this run: the Coin prices after the discount, the Ticket prices and
/// each relic's next level.
pub fn run_shop_prices(state_json: &str, content_json: &str) -> Result<String, String> {
    let state: RunState = parse("runShopPrices: the state", state_json)?;
    let content: RunContent = parse("runShopPrices: the content", content_json)?;
    to_json(&jackioh_run::run_shop_prices(&state, &content))
}

/// The Embers that raise the starting deck from `level` to the next, or `null` at the ladder's top.
pub fn run_level_cost(level_json: &str) -> Result<String, String> {
    let level: usize = parse("runLevelCost: the level", level_json)?;
    to_json(&jackioh_run::run_level_cost(level))
}

/// The run's numbers the screens show, so the client states none (CLAUDE.md rule 9).
pub fn run_constants() -> Result<String, String> {
    to_json(&jackioh_run::run_constants())
}

/// A seed of `RUN_SEED_LENGTH` capital letters drawn from any text.
pub fn run_seed(source_json: &str) -> Result<String, String> {
    let source: String = parse("runSeed: the source", source_json)?;
    to_json(&jackioh_run::run_seed(&source))
}

/// The daily run's seed: the date's and the day's run number.
pub fn run_daily_seed(date_json: &str, n_json: &str) -> Result<String, String> {
    let date: String = parse("runDailySeed: the date", date_json)?;
    let n: u32 = parse("runDailySeed: the run number", n_json)?;
    to_json(&jackioh_run::run_daily_seed(&date, n))
}

// The Infinite Assault (docs/infinite-assault.md IA1, IA5, IA9)

/// "2026-11-23" -> "assault-2026-11-23", or refused.
pub fn assault_day_seed(date_json: &str) -> Result<String, String> {
    let date: String = parse("assaultDaySeed: the date", date_json)?;
    to_json(&jackioh_run::assault_day_seed(&date)?)
}

/// The set's cards by tag + assault.json.
pub fn assault_catalog_content(catalog_json: &str) -> Result<String, String> {
    let catalog: CardDefs = parse("assaultCatalogContent: the catalog", catalog_json)?;
    to_json(&jackioh_run::assault_catalog_content(&catalog))
}

/// Shipped stand-ins until the release.
pub fn assault_placeholder_content(catalog_json: &str) -> Result<String, String> {
    let catalog: CardDefs = parse("assaultPlaceholderContent: the catalog", catalog_json)?;
    to_json(&jackioh_run::assault_placeholder_content(&catalog))
}

/// R4597000: the Assault's content for the browser: `assault_catalog_content`, since the release.
pub fn assault_content() -> Result<String, String> {
    to_json(&jackioh_run::assault_catalog_content(engine::registered_catalog()))
}

/// R3496000, R4597000: `AssaultContent` for a catalog version: the build's own answers
/// `assault_content()`, and so does a carried version, since a patch's snapshot holds only the sets that
/// ship (R1420) and the Assault's content is its own set's cards alone, so an open attempt deals the
/// same day across a daily patch; any other version answers `null`.
pub fn assault_content_at(version_json: &str) -> Result<String, String> {
    let version: String = parse("assaultContentAt: the version", version_json)?;
    if version == jackioh_cards::catalog_version() || jackioh_cards::shipped_catalog(&version).is_some() {
        return assault_content();
    }
    Ok("null".to_owned())
}

/// The day's deal: 20 levels and their escalations, or refused.
pub fn assault_day(date_json: &str, content_json: &str) -> Result<String, String> {
    let date: String = parse("assaultDay: the date", date_json)?;
    let content: AssaultContent = parse("assaultDay: the content", content_json)?;
    to_json(&jackioh_run::assault_day(&date, &content)?)
}

/// `{ state }` for an attempt started, `{ error }` for a setup the attempt refuses.
pub fn assault_create(setup_json: &str, record_json: &str, day_json: &str) -> Result<String, String> {
    let setup: AssaultSetup = parse("assaultCreate: the setup", setup_json)?;
    let record: AssaultRecord = parse("assaultCreate: the record", record_json)?;
    let day: AssaultDay = parse("assaultCreate: the day", day_json)?;
    outcome("state", jackioh_run::assault_create(&setup, &record, &day))
}

/// `{ state }` after one action, `{ error }` for an action the attempt refuses.
pub fn assault_reduce(state_json: &str, day_json: &str, action_json: &str) -> Result<String, String> {
    let state: AssaultState = parse("assaultReduce: the state", state_json)?;
    let day: AssaultDay = parse("assaultReduce: the day", day_json)?;
    let action: AssaultAction = parse("assaultReduce: the action", action_json)?;
    outcome("state", jackioh_run::assault_reduce(&state, &day, &action))
}

/// The fight being played (`AssaultFightSetup`), or `null` outside one.
pub fn assault_fight_setup(state_json: &str, day_json: &str) -> Result<String, String> {
    let state: AssaultState = parse("assaultFightSetup: the state", state_json)?;
    let day: AssaultDay = parse("assaultFightSetup: the day", day_json)?;
    to_json(&jackioh_run::assault_fight_setup(&state, &day))
}

/// `{ action }` for the `FightOver` a finished fight sends, `{ error }` for a game that reports none.
pub fn assault_fight_report(game_json: &str, human_json: &str) -> Result<String, String> {
    let game: ReplayInput = parse("assaultFightReport: the game", game_json)?;
    let human: PlayerId = parse("assaultFightReport: the human", human_json)?;
    outcome("action", jackioh_run::assault_fight_report(&game, human))
}

/// The day's record folded with the attempt's progress.
pub fn assault_record(record_json: &str, state_json: &str) -> Result<String, String> {
    let record: AssaultRecord = parse("assaultRecord: the record", record_json)?;
    let state: AssaultState = parse("assaultRecord: the state", state_json)?;
    to_json(&jackioh_run::assault_record(&record, &state))
}

/// `{ state }` for an attempt file folded, `{ error }` naming the first refused step.
pub fn assault_fold(file_json: &str, day_json: &str) -> Result<String, String> {
    let file: AssaultFile = parse("assaultFold: the file", file_json)?;
    let day: AssaultDay = parse("assaultFold: the day", day_json)?;
    outcome("state", jackioh_run::assault_fold(&file, &day))
}

/// The Assault's numbers the screens show, so the client states none (CLAUDE.md rule 9).
pub fn assault_constants() -> Result<String, String> {
    to_json(&jackioh_run::assault_constants())
}

/// The day's Assault deck: practice's fresh random deck for a human (R258's draw, `banned: []`),
/// seeded `{day seed}-deck`, no lean (IA5).
pub fn assault_day_deck(date_json: &str) -> Result<String, String> {
    let date: String = parse("assaultDayDeck: the date", date_json)?;
    let day_seed = jackioh_run::assault_day_seed(&date)?;
    let seed = format!("{day_seed}-deck");
    let mut rng = Rng::new(&seed, 0);
    let deck = jackioh_ai::build_ai_deck(
        &mut rng,
        DECK_SIZE,
        &jackioh_ai::AiDeckOptions {
            banned: Some(Vec::new()),
            gated_sets: Some(Vec::new()),
            ..Default::default()
        },
    );
    to_json(&deck)
}

// The engine (SURFACE §6.1)

/// `GameState` from JSON arguments.
pub fn create_game(args_json: &str) -> Result<String, String> {
    let args: CreateGameArgs = parse("createGame", args_json)?;
    check_decks(&args, SetupKind::New)?;
    returned_state(engine::create_game(&args))
}

/// `ReduceResult`: `{ state, events, error? }`.
pub fn begin_game(state_json: &str) -> Result<String, String> {
    let state = state_of("beginGame", state_json)?;
    reduce_result_json(engine::begin_game(&state))
}

/// `ReduceResult`. An illegal action is refused in `error`, never thrown (SURFACE §6.1).
pub fn reduce(state_json: &str, action_json: &str) -> Result<String, String> {
    let state = state_of("reduce", state_json)?;
    let action: Action = parse("reduce: the action", action_json)?;
    reduce_result_json(engine::reduce(&state, &action))
}

/// `ActionBody[]`: everything `player` may legally do now.
pub fn legal_actions(state_json: &str, player_id: &str) -> Result<String, String> {
    let state = state_of("legalActions", state_json)?;
    to_json(&engine::legal_actions(&state, player(player_id)?))
}

/// `PlayerView`: the only window the client has onto the game (SPEC §10.8).
pub fn view_for(state_json: &str, player_id: &str) -> Result<String, String> {
    let state = state_of("viewFor", state_json)?;
    to_json(&engine::view_for(&state, player(player_id)?))
}

/// `"p1"`, `"p2"`, or `""` when no seat owes an action.
pub fn seat_to_act(state_json: &str) -> Result<String, String> {
    let state = state_of("seatToAct", state_json)?;
    Ok(engine::seat_to_act(&state).map_or_else(String::new, |seat| seat.as_str().to_string()))
}

/// SURFACE §5.2's hash, eight lower-case hex digits.
pub fn hash_state(state_json: &str) -> Result<String, String> {
    let state = state_of("hashState", state_json)?;
    Ok(engine::hash_state(&state))
}

/// `{ state, errors: [{ nonce, error }] }`. Setup is checked first; refused actions are collected.
pub fn fold(args_json: &str) -> Result<String, String> {
    // The fold's input is `createGame`'s plus `log`, so the same JSON reads as both.
    let setup: CreateGameArgs = parse("fold", args_json)?;
    check_decks(&setup, SetupKind::Recorded)?;
    let args: FoldArgs = parse("fold", args_json)?;
    to_json(&engine::fold(&args))
}

/// R768: `ReplayOpen`. The setup is checked as `fold` checks it, under the catalog the game was played
/// on (R767000): this build's own or one it carries. A game of any other version is refused as
/// `earlier_patch` before its decks are read.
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

/// R768: `ReplayPage`, `{ from, steps: [{ step, turn, view }], reduces }`.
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

/// `CardInstance` JSON, or `"null"` when no card has that id.
pub fn find_instance(state_json: &str, instance_id: &str) -> Result<String, String> {
    let state = state_of("findInstance", state_json)?;
    to_json(&engine::find_instance(&state, instance_id))
}

/// R3100000: `CombatForecast`, `{ attacks: AttackForecast[], lethal }`: what each attack `seat` may declare
/// would do, as the board shows it, for the tutorial's coach (`engine::combat_forecast`). It reads nothing a
/// seat could not see and asks no clock.
pub fn combat_forecast(state_json: &str, seat: &str) -> Result<String, String> {
    let state = state_of("combatForecast", state_json)?;
    to_json(&engine::combat_forecast(&state, player(seat)?))
}

/// `EmoteId[]`: emote hand `seat` is dealt for `seed` (R1341), matching the match actor (R1342).
pub fn deal_emote_hand(seed: &str, seat: &str) -> Result<String, String> {
    to_json(&engine::deal_emote_hand(seed, player(seat)?))
}

/// R1420's preview, in the browser: from this call on, for the module's life, `sets` (`SetName[]`) count
/// as sets that ship, as the testkit's `preview_sets` does on a test's thread. Only a module built with the
/// `preview` feature can preview (the development, unit-test and e2e builds, not the production bundle);
/// any other refuses a set (#552's play-through).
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

#[cfg(not(feature = "preview"))]
fn preview(sets: &[engine::SetName]) -> Result<(), String> {
    if sets.is_empty() {
        return Ok(());
    }
    Err(
        "previewSets: this module was built without the `preview` feature, so it previews no set (R1420)"
            .to_owned(),
    )
}

// The AI (SURFACE §9)

/// Whether `seat` owes an action the AI should take now (R187, R188).
pub fn ai_to_act(state_json: &str, seat: &str) -> Result<bool, String> {
    let state = state_of("aiToAct", state_json)?;
    Ok(jackioh_ai::ai_to_act(&state, player(seat)?))
}

/// R3498000: a host's clock for one search, the deadline and the wrap-up `AI_WRAP_UP_SHARE` of the way
/// there from the call's start (`jackioh_ai::wrap_up_after_ms`). None for `deadline_ms <= 0`: then no
/// clock is read at all (the C module's `no_clock`).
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

    /// The hard stop: the deadline has passed.
    fn should_stop(&self) -> bool {
        (self.now_ms)() >= self.deadline_ms
    }

    /// The beam's stop (`AiOptions.wrap_up`): the wrap-up has passed.
    fn wrap_up(&self) -> bool {
        (self.now_ms)() >= self.wrap_up_ms
    }
}

/// One of `decide`'s clock callbacks, `AiOptions.should_stop` or `wrap_up`.
type ClockPoll<'a> = Option<&'a dyn Fn() -> bool>;

/// `decide`'s two callbacks, `stop` and `wrap`: none without a clock.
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

/// `{ decision: Decision | null, rngCursor }`. The AI draws only from its own stream, rebuilt here from
/// `(rngSeed, rngCursor)`; the cursor it stopped at comes back so the caller resumes it there. Once
/// `now_ms()` passes `deadline_ms` the search answers with its best so far, and past its wrap-up, the
/// share `AI_WRAP_UP_SHARE` of the time left at the call, its beam explores no further so that the reply
/// and the other worlds still run (R3498000, `SearchClock`); `deadline_ms <= 0` means no clock, so the
/// decision depends only on `(state, seed, cursor, budget)`.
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

/// R2102000: whether `seat` has a sure win this turn by what it can see (`jackioh_ai::lethal_hint`), the
/// practice AI's lethal hint. A search still running once `now_ms()` passes `deadline_ms` lights nothing,
/// and `deadline_ms <= 0` means no clock.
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

/// `{ deck, rngCursor }`. Every key but `rngSeed`, `rngCursor` and `size` is `AiDeckOptions`' own, read
/// by its own serde, so an absent `banned` (the shadow ban), an absent `theme` (roll one) and a `null`
/// one (none) keep their meanings, and so does an absent `leanSet` (no lean, R1370).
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

/// `{ action: ActionBody | null, rngCursor }`: §10.7's random policy, whose default skip set is
/// `jackioh_ai::random_action`'s, drawing from `(rng_seed, rng_cursor)`.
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

// The engine's tables the web's tests read (`subsystems.*`)

/// ME-CRAFT (Meditative #17, R880): the engine's own verdict on a recipe at the chosen cost, so the
/// block editor shows what the reducer will say and the client decides nothing (CLAUDE.md rule 7).
/// `prompt_json` is the open prompt's `{ craftMode, craftOffer }` (either absent), so the verdict is the
/// one its answer gets: the mode's frame and points (R3043000) and the offer's blocks (R1563007).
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

/// The slice of a craft prompt `craft_preview` reads: `PendingPromptView`'s own fields.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct CraftPrompt {
    #[serde(default)]
    craft_mode: Option<engine::CraftMode>,
    #[serde(default)]
    craft_offer: Option<engine::CraftOffer>,
}

/// `{ chaosEffects: [{label}], chaosPlusEffects: [{label}], chaosMedEffects: [{label}], heroPowerNames,
/// heroPowers: [{name, x, title, radiantTitle, label, radiantLabel}] }`.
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

/// `checkDeckDraft`'s input as it crosses: TypeScript's two predicates cannot, so the page answers them
/// first. `deckable` is every distinct card id of `cards` that `isDeckable` accepted; `portraitKnown` is
/// `isPortrait(portrait)`, absent when the page had no `isPortrait` or no portrait to ask about (D5 then
/// has nothing to check against).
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
/// each definition is laid over a registered one with `token: false` and no tags, its own fields winning.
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

/// One validator call by its TypeScript name; the input and the output are that function's argument
/// and result, as JSON (SURFACE §10.1). `checkDeckDraft` takes `DeckDraftRequest` above.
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

// The Conquest series rules (SPEC §9.5, R330 to R337; #3098)

/// One call of `jackioh_shared::series`, the Conquest series rules the server calls natively: the input
/// is a `SeriesCall` (`{ "call": "pickDeck", "series": …, "seat": "p1", "slot": 2, "now": … }`), the
/// output a `SeriesAnswer` (`{ "row": … }`, `{ "refused": … }`, or the read). The host holds the
/// `SeriesRow` and hands it back on every call, and passes the time in (`crates/shared/README.md`, the
/// host contract). A rules refusal is the returned `refused`, never an error: only a call that does not
/// parse is one. No decision is made here.
pub fn series(call_json: &str) -> Result<String, String> {
    let call: jackioh_shared::series::SeriesCall = parse("series: the call", call_json)?;
    to_json(&jackioh_shared::series::apply(&call))
}

// The loadout visibility rule (SPEC §10.8, R1834003, R3013002; #3102)

/// One call of `jackioh_shared::loadout`, the rule that keeps a decklist from leaking through a seat's
/// cosmetics, which the server calls natively: the input is a `LoadoutCall`
/// (`{ "call": "cardsDue", "shown": …, "loadouts": …, "sent": … }`), the output a `LoadoutAnswer`
/// (`{ "dealt": … }`, `{ "shown": … }` or `{ "due": { "cards": …, "sent": … } }`). The host holds the deal
/// of a match and each receiver's `sent` set and hands them back on every call (`crates/shared/README.md`,
/// the host contract). No decision is made here.
pub fn loadout(call_json: &str) -> Result<String, String> {
    let call: jackioh_shared::loadout::LoadoutCall = parse("loadout: the call", call_json)?;
    to_json(&jackioh_shared::loadout::apply(&call))
}

// What a card face prints (#3106; `jackioh_shared::face`)

/// One call of `jackioh_shared::face`, the card face model: the input is a `FaceCall`
/// (`{ "call": "card", "source": …, "locale": "zh-CN" }`, `live`, `view`, `named`, `text` or `wordDiff`), the
/// output a `FaceAnswer` (`{ "answer": "face", "face": … }`, `faces`, `rich`, `diff` or `noFace`). The
/// catalog is the one `init` registered; the locale comes in as an argument, and the answer is final text as
/// spans in the reader's words (`crates/shared/README.md`, the host contract). No decision is made here.
pub fn face(call_json: &str) -> Result<String, String> {
    let call: jackioh_shared::face::FaceCall = parse("face: the call", call_json)?;
    to_json(&jackioh_shared::face::apply(&call))
}

// The game log's lines (#3108; `jackioh_shared::log`)

/// One call of `jackioh_shared::log`, the game log's lines: the input is a `LogCall`
/// (`{ "call": "view", "view": …, "locale": "zh-CN" }`, or `gap`), the output a `LogAnswer`
/// (`{ "answer": "lines", "lines": [ … ] }`, a line or `null` for each event of the view's window, or
/// `{ "answer": "line", "line": … }`). The catalog is the one `init` registered; the locale comes in as an
/// argument, and each line is final text as spans in the reader's words, naming only what the view lets its
/// viewer read (`crates/shared/README.md`, the host contract). No decision is made here.
pub fn log(call_json: &str) -> Result<String, String> {
    let call: jackioh_shared::log::LogCall = parse("log: the call", call_json)?;
    to_json(&jackioh_shared::log::apply(&call))
}

// The match host's machine (#3101; SPEC §9.2, §9.3, §9.5)

/// One call of `jackioh_shared::host`, the match host's decisions the server calls natively: the input is
/// a `HostCall` (`{ "call": "stepDuel", "host": …, "event": …, "now": … }`), the output a `HostAnswer`
/// (`{ "answer": "stepped", "host": …, "outputs": [ … ] }`, or the read). The host holds the `DuelHost` as
/// JSON and hands it back on every call, and passes the time in (`crates/shared/README.md`, the host
/// contract); the outputs are carried out by the host in order. The machine reduces under the catalog
/// this module registered. No decision is made here.
pub fn host(call_json: &str) -> Result<String, String> {
    let call: jackioh_shared::host::boundary::HostCall = parse("host: the call", call_json)?;
    jackioh_cards::register_all();
    to_json(&jackioh_shared::host::boundary::apply(call))
}

// The ranked ladder (SPEC §9.12, R603–R612; #3105)

/// One call of `jackioh_shared::ranked`, the ranked ladder's rules the server calls natively: the input is a
/// `RankedCall` (`{ "call": "rateGame", "game": { "standings": …, "sides": …, … } }`, `planSeason`, `softReset`,
/// `visibleRank`, `peakBadge` or `jloriousOrder`), the output a `RankedAnswer` (`{ "game": … }`, `{ "season":
/// … }`, …). The host holds the ladder's records, passes the time and the season's dates in, and writes what
/// the answer says (`crates/shared/README.md`, the host contract). No decision is made here.
pub fn ranked(call_json: &str) -> Result<String, String> {
    let call: jackioh_shared::ranked::RankedCall = parse("ranked: the call", call_json)?;
    to_json(&jackioh_shared::ranked::apply(&call))
}

// The ladder bots (SPEC §9.12, R1452; #3103)

/// One call of `jackioh_shared::bots`, the decisions around a ladder bot the server calls natively: the
/// pool's size, who grinds, a new bot, its decks and trio, the empty-queue pairing and a series pick. The
/// input is a `BotCall` (`{ "call": "chooseBot", "ticket": …, "bots": …, … }`), the output a `BotAnswer`.
/// The host reads its store into plain records and writes what comes out (`crates/shared/README.md`, the
/// host contract). The deals read the catalog this module registered. No decision is made here.
pub fn bots(call_json: &str) -> Result<String, String> {
    let call: jackioh_shared::bots::boundary::BotCall = parse("bots: the call", call_json)?;
    jackioh_cards::register_all();
    to_json(&jackioh_shared::bots::boundary::apply(call))
}

/// The move a ladder bot owes: the input is a `DecideCall` (`{ "host": <the DuelHost>, "request": <the
/// DecideRequest the machine made> }`), the output the `BotChoice` to feed the machine back as
/// `{ "event": "decided", … }`. Once `now_ms()` passes `deadline_ms` the search answers with its best so far,
/// its beam wrapped up as `ai_decide`'s is (R3498000); `deadline_ms <= 0` means no clock, so the decision
/// depends only on its inputs and the strength's budget.
pub fn bot_decide(call_json: &str, deadline_ms: f64, now_ms: fn() -> f64) -> Result<String, String> {
    // The clock starts before the parse, which the time limit covers.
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

// The collection economy's decisions (SPEC §14.3 to §14.7; #3104)

/// One call of `jackioh_shared::economy`, the economy's decisions the server calls natively: the input is an
/// `EconomyCall` (`{ "call": "openCardPack", "records": …, "pack": "global", "seed": "…", "now": … }`), the
/// output an `EconomyAnswer` (`{ "opened": … }`, `{ "cosmeticOpened": … }`, `{ "filled": … }`,
/// `{ "reward": … }` or `{ "refused": … }`). The host reads the records from its store, passes the seed and
/// the time in, and writes the answer's grants back (`crates/shared/README.md`, the host contract). A pool,
/// a registry or a catalog version a call leaves out is the one compiled in. A rules refusal is the returned
/// `refused`, never an error: only a call that does not parse is one. No decision is made here.
pub fn economy(call_json: &str) -> Result<String, String> {
    let call: jackioh_shared::economy::boundary::EconomyCall = parse("economy: the call", call_json)?;
    to_json(&jackioh_shared::economy::boundary::apply(&call))
}

// Duos co-op (#936 SPEC S4, S8): the bodies over two duels, for `/dev/duos`'s four-seat hotseat. They
// mirror the 1v1 ones but Duos states are not cached: only the dev route plays them. Only the `duos`
// feature builds them, which `scripts/build-wasm.sh` turns on for the dev server only
// (`JACKIOH_WASM_DUOS=1`, apps/web's `predev`); without it each body answers the reason, as
// `preview_sets` does without `preview`, so the modules export the same functions either way.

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

    /// The deck a seat's options name.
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

    /// The setup check for the four seats, in its order (every handicap, then every deck against its
    /// seat's size): each duel is a `create_game`, which panics on a bad setup, so a refusal is named
    /// here, with the engine's own message and the seat's name as its label.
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

    /// A `DuosState` argument, out of its envelope.
    fn duos_state_of(what: &str, state_json: &str) -> Result<DuosState, String> {
        parse(&format!("{what}: the state"), unwrapped(state_json))
    }

    /// `DuosReduceResult`'s JSON as the 1v1 result's: `{"state":…,"events":[…]}` plus `"error"` on a refusal.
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

    /// `DuosState` from options JSON.
    pub fn duos_create(options_json: &str) -> Result<String, String> {
        let options: DuosCreateOptions = parse("duosCreate", options_json)?;
        check_duos_setup(&options)?;
        to_json(&duos_engine::duos_create(&options))
    }

    /// `{ state, events, error? }`: both duels set up, all four mulligans open (B1, B2).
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

    /// `DuosActionBody[]`: everything `seat` may do now.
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

#[cfg(not(feature = "duos"))]
mod duos_bodies {
    /// What every Duos body answers in a module built without them.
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

pub use duos_bodies::{duos_begin, duos_create, duos_legal_actions, duos_reduce, duos_view_for};

#[cfg(test)]
mod engine_body_tests {
    use super::*;

    /// A new game's arguments: two of the AI's decks at the standard size, as `crates/wasm/c`'s tests deal
    /// them.
    fn args(seed: &str) -> String {
        jackioh_cards::register_all();
        let deck = |rng_seed: &str| -> Value {
            let options = json!({ "rngSeed": rng_seed, "size": engine::config::DECK_SIZE }).to_string();
            let built: Value = serde_json::from_str(&build_ai_deck(&options).unwrap()).unwrap();
            built["deck"].clone()
        };
        json!({ "seed": seed, "decks": [deck("deck-a"), deck("deck-b")] }).to_string()
    }

    /// SURFACE §6.1: `createGame`, `beginGame` and `reduce` answer the engine's own results exactly as
    /// serde writes them, a refused action's `error` among them.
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

    /// R184: a deck one card short is refused before the engine sees it, in `validate_setup`'s own words.
    #[test]
    fn create_game_refuses_a_short_deck_with_the_engines_message() {
        let mut setup: CreateGameArgs = serde_json::from_str(&args("short")).unwrap();
        setup.decks.0.pop();
        let refusal = engine::validate_setup(&setup, engine::registered_catalog(), SetupKind::New)
            .expect_err("a deck one card short");
        assert_eq!(create_game(&to_json(&setup).unwrap()), Err(refusal.to_string()));
    }

    /// The state cache: a state handed back, bare or in its envelope, is the one kept under its text, and
    /// it stays kept beside a second game's.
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

    /// A text one byte off the kept one is parsed, never matched, so the answer never hangs on the cache.
    #[test]
    fn a_text_one_byte_off_is_parsed_not_matched() {
        let a = create_game(&args("cache-a")).unwrap();
        let b = a.replace("\"cache-a\"", "\"cache-b\"");
        assert_eq!((a.len(), a == b), (b.len(), false));
        assert_eq!(state_of("test", &a).unwrap().seed, "cache-a");
        assert_eq!(state_of("test", &b).unwrap().seed, "cache-b");
    }

    /// SURFACE §11.3, R767000: the catalog, its version and the versions carried for replays, as the cards
    /// crate holds them.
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

    /// R3496000: `run_content_at` answers the build's own content for the build's version, a carried
    /// version's content over its shipped catalog, and `null` for any other version.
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

    /// The content Part B's tests deal from: the catalog's.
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

    /// `{ state }` or `{ error }`, as the body answers it.
    #[derive(serde::Deserialize)]
    struct StateAnswer {
        state: Option<RunState>,
        error: Option<String>,
    }

    /// `{ action }` or `{ error }`, as the fight-report body answers it.
    #[derive(serde::Deserialize)]
    struct FightAnswer {
        action: Option<RunAction>,
        error: Option<String>,
    }

    // B12: the content body serializes `run_catalog_content` over the compiled-in catalog.
    #[test]
    fn run_content_body_serializes_content() {
        let content = content();
        let text = run_content().unwrap();
        assert_eq!(serde_json::from_str::<RunContent>(&text).unwrap(), content);
    }

    // B12: the setup check answers `null` for a valid setup and the reason for a bad seed.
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

    // B12: create answers `{ state }` for a valid setup and `{ error }` for a bad seed.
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

    // B12: a `go` from the initial Map answers `{ state }`, a `gainMaxHp` answers `{ error }`.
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

    // B12: folding one `go` answers `{ state }`, folding a `gainMaxHp` names the refused step.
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

    // B12: `null` before the first step, the fight's setup after a `go`.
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

    // B12: a valid but unfinished fight reports `{ error }`, not a `FightOver`.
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

    // B12: the score body serializes `run_score`'s number.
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

    // B12: the embers body serializes `run_embers`' number.
    #[test]
    fn run_embers_body_serializes_number() {
        let text = run_embers("250").unwrap();
        assert_eq!(
            serde_json::from_str::<i64>(&text).unwrap(),
            jackioh_run::run_embers(250)
        );
    }

    // B12: the max-HP body serializes `run_max_hp`'s number.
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

    // B12: the shop-prices body serializes `run_shop_prices`.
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

    // B12: the level cost is a number, and `null` at the ladder's top.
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

    // B12: the constants body serializes `run_constants`.
    #[test]
    fn run_constants_body_serializes_constants() {
        let text = run_constants().unwrap();
        assert_eq!(
            serde_json::from_str::<jackioh_run::RunConstants>(&text).unwrap(),
            jackioh_run::run_constants()
        );
    }

    // B12: the seed body serializes `run_seed`'s letters.
    #[test]
    fn run_seed_body_serializes_seed() {
        let text = run_seed("\"anything\"").unwrap();
        assert_eq!(
            serde_json::from_str::<String>(&text).unwrap(),
            jackioh_run::run_seed("anything")
        );
    }

    // B12: the daily-seed body serializes `run_daily_seed`'s seed.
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

        // The fight being played: only once the attempt is in its fight.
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

    // R3496000: content_at for the current version answers assault_content(); unknown version answers null.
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

    // R4597000: since the release the browser deals from the set's real cards: `assault_content()` is
    // `assault_catalog_content` over the build's catalog, its twelve Commanders among them, and a carried
    // version answers the same content.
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
        // A carried version's snapshot holds no Assault card (R1420: only the sets that ship), and beside
        // it only the Assault tokens its cards make (R5575000), so it answers the build's own content,
        // twelve Commanders and all, and an open attempt folds on.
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
}

#[cfg(test)]
mod face_body_tests {
    use super::*;
    use serde_json::Value;

    /// The body is `jackioh_shared::face::apply` over JSON: a card in, its face out, in the locale it is asked in.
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

    /// The body is `jackioh_shared::log::apply` over JSON: a view's events in, a line for each out, in the
    /// locale it is asked in.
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

    /// The body is `jackioh_shared::series::apply` over JSON: the row it answers is the next call's input.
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

        // A pick is final: the second is a refusal the host reads, not an error.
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

    /// The body is `jackioh_shared::loadout::apply` over JSON: the `sent` set it answers is the next call's input.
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

        // Handed back, nothing is sent twice.
        let again = json!({
            "call": "cardsDue", "shown": [["p1", "core-001"]], "loadouts": loadouts, "sent": due["due"]["sent"],
        });
        let again: Value = serde_json::from_str(&loadout(&again.to_string()).unwrap()).unwrap();
        assert_eq!(again["due"]["cards"], json!([]));
    }

    /// R1834002: a seat's loadout as its match starts is the body too: the picks the host read in, the loadout out.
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

    /// The body is `jackioh_shared::ranked::apply` over JSON.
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
        // Both season rows were made from nothing, a game each.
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

    /// The body is `jackioh_shared::economy::boundary::apply` over JSON: the opening it answers holds the
    /// grants a store writes, and a pack not held is a refusal the host reads, not an error.
    #[test]
    fn economy_body_answers_an_opening_and_a_refusal() {
        let call =
            json!({ "call": "openCardPack", "records": records(1), "pack": "global", "seed": "s", "now": 1 });
        let opened: Value = serde_json::from_str(&economy(&call.to_string()).unwrap()).unwrap();
        assert_eq!(opened["opened"]["slots"].as_array().map(Vec::len), Some(5));
        assert_eq!(opened["opened"]["grants"][0]["kind"], "inventory");
        assert_eq!(opened["opened"]["grants"][0]["delta"], -1);
        // The same call, the same opening.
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
        /// The fake clock's time, in ms.
        static NOW: Cell<f64> = const { Cell::new(0.0) };
    }

    fn fake_now() -> f64 {
        NOW.with(Cell::get)
    }

    fn at(ms: f64) {
        NOW.with(|now| now.set(ms));
    }

    /// A clock a body must never read.
    fn never_read() -> f64 {
        unreachable!("no deadline, no clock")
    }

    /// R3498000: the wrap-up falls `AI_WRAP_UP_SHARE` of the way from the call's start to its deadline;
    /// only it fires between the two, and both past the deadline. No deadline reads no clock.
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
