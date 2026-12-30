//! The card test harness (BUILD M4-T3; SURFACE §8); its `mod tests` tests the harness itself.
//!
//! Card tests call `jackioh_cards::register_all()` or install fixtures
//! (`register_catalog`/`register_scripts`, thread-local, SURFACE §8). Scenarios are built by engine
//! functions, never state literals, so they have every field the engine adds.
//!
//! DEFAULTS (`seed`, `turn`, `active` change them): seed "jackioh-harness", active "p1", turn 9: the active
//! side has started 5 turns and is at MAX_MANA, the other 4 and one short of it (§2.3, §2.5: `turnsStarted`
//! follows `active`/`turn`); `SideSetup.mana` sets `current` only. The scenario starts in `main`, skipping the mulligan,
//! `begin_game` and the opening `start_turn`: setup draws nothing, fires no trigger, `field` units are not
//! summoning sick, both exertions unspent.
//!
//! SIDE SETUP (each key's rule is on its `FieldEntry` or `CostSetup` field): `def` and `defId` are aliases,
//! exactly one required; a bare string is `{ def }`. `radiant: true` works in any zone, a library's top
//! included (#21, #23). An entry's row comes from its def's type (`row` overrides it); a Spell is refused in
//! either (§3.2). Lanes are handed out per row, `field` first: a named `lane` is kept, the rest take the
//! leftmost free zone; a `stack: true` entry buries the card in its lane, so a pile's list reads bottom-first
//! (R13). A side key the harness does not read panics by name, so a stray `units` never leaves a side
//! silently empty (#6446).
//!
//! STRING REFERENCES, first match wins: an instance id existing now, a catalog id, a SPEC §5 index (`"43"`,
//! `"51.1"`, `"T-rush"`), a card name (exact, then case-insensitive). The last three take the first instance
//! of that def, the active player's first: hand, unit zones (lane by lane, a pile's top first), backrow,
//! graveyard, exile, library, resolving. `play` searches hands only, `attack`/`switch_position` the field
//! only. No match panics listing what was there; for one of several copies pass the `CardInstance`. A
//! stand-in id (`stand_in.rs`, #3486) names the card it builds.
//!
//! INSTANCES ARE SNAPSHOTS, stale after a step: methods re-resolve them by `id`, but read state with
//! `s.card(inst)`, `s.unit(p, lane)` or `s.expect_stats(…)`.
//!
//! `end_turn()` is one `endTurn`: the opponent takes a real turn, so two calls bring yours back. A turn with
//! nothing meaningful left auto-ends (`turnAutoEnded`, §2.5), so tests crossing turns give each side a card
//! or unit. `start_turn()` keeps the turn.
//!
//! `expect_in_zone(card, "field")` counts unit zones and the backrow, buried cards included; `"gone"` is in
//! no pile (§3.2 / R11). `expect_refused` and `expect_refused_with` pass on refusals alone (#1247),
//! `expect_throw_with` on other panics. `view()` is `view_for` (§10.8).

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};

use indexmap::IndexMap;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::layers::{UnitView, unit_view};
pub use crate::position::{
    BackrowSetup, CostSetup, DefRef, FieldEntry, FieldSetup, GamePosition, PileEntry, PileSetup, SideSetup,
};
use crate::position::{BuildExtras, def_ids_for, def_of};
use crate::rng::Rng;
use crate::script::{CardScripts, EngineSink};
use crate::state::{
    CardInstance, GameState, LastBoardInput, PendingChoice, PromptOption, find_instance, find_instance_mut,
    new_instance,
};
use crate::subsystems::fuse::{FuseArgs, fuse};
use crate::wire::{
    Action, ActionBody, CardDef, CardDefs, CardType, GameEvent, GameEventType, PLAYER_IDS, PlayerId,
    PlayerView, RevealAt, Row, Selection, Zone, ZoneChoice, ZoneName, opponent_of,
};
use crate::zones::{ZoneSlot, row_size};

pub const DEFAULT_SEED: &str = "jackioh-harness";
/// A mid-game board (DEFAULTS).
pub const DEFAULT_TURN: i32 = 9;

// Test-only registries (SURFACE §8)

// SURFACE §3's one exception to "no mutable statics", `testkit` only: each leaks a bounded few `&'static`s,
// handed out like the `OnceLock`'s.
thread_local! {
    static CATALOG_OVERRIDE: Cell<Option<&'static CardDefs>> = const { Cell::new(None) };
    static CATALOG_VERSION_OVERRIDE: Cell<Option<&'static str>> = const { Cell::new(None) };
    static SCRIPTS_OVERRIDE: Cell<Option<&'static IndexMap<String, CardScripts>>> = const { Cell::new(None) };
    static WIN_RATES_OVERRIDE: Cell<Option<&'static crate::win_rates::WinRateTable>> =
        const { Cell::new(None) };
    static CODE_BLOCKS_OVERRIDE: Cell<Option<crate::catalog::CodeBlocks>> = const { Cell::new(None) };
    static SHIPPED_OVERRIDE: Cell<Option<&'static [crate::catalog::ShippedCatalog]>> = const { Cell::new(None) };
    static PAST_DEFS_OVERRIDE: Cell<Option<&'static [CardDef]>> = const { Cell::new(None) };
    static CARD_METRICS_OVERRIDE: Cell<Option<crate::catalog::CardMetrics>> = const { Cell::new(None) };
    static MARKETPLACE_TABLE_OVERRIDE: Cell<Option<&'static [crate::config::MarketLot]>> =
        const { Cell::new(None) };
}

/// `catalog::registered_catalog()` here, at version `"test"`, until `clear_overrides()`.
pub fn register_catalog(defs: CardDefs) {
    register_catalog_as(defs, "test");
}

/// `register_catalog` at `catalog_version`.
pub fn register_catalog_as(defs: CardDefs, catalog_version: &str) {
    let defs: &'static CardDefs = Box::leak(Box::new(defs));
    let version: &'static str = Box::leak(catalog_version.to_string().into_boxed_str());
    CATALOG_OVERRIDE.with(|cell| cell.set(Some(defs)));
    CATALOG_VERSION_OVERRIDE.with(|cell| cell.set(Some(version)));
}

/// `scripts::script_of()`'s whole registry here until `clear_overrides()`.
pub fn register_scripts(scripts: IndexMap<String, CardScripts>) {
    let scripts: &'static IndexMap<String, CardScripts> = Box::leak(Box::new(scripts));
    SCRIPTS_OVERRIDE.with(|cell| cell.set(Some(scripts)));
}

/// `register_catalog` and `register_scripts` over cards that are already `'static`, leaking nothing: what a
/// test support `static` hands each test's thread (#8780). Every other override stays as it is.
pub fn register_shared_cards(defs: &'static CardDefs, scripts: &'static IndexMap<String, CardScripts>) {
    CATALOG_OVERRIDE.with(|cell| cell.set(Some(defs)));
    CATALOG_VERSION_OVERRIDE.with(|cell| cell.set(Some("test")));
    SCRIPTS_OVERRIDE.with(|cell| cell.set(Some(scripts)));
}

pub fn catalog_override() -> Option<&'static CardDefs> {
    CATALOG_OVERRIDE.with(Cell::get)
}

pub fn catalog_version_override() -> Option<&'static str> {
    CATALOG_VERSION_OVERRIDE.with(Cell::get)
}

pub fn scripts_override() -> Option<&'static IndexMap<String, CardScripts>> {
    SCRIPTS_OVERRIDE.with(Cell::get)
}

/// ME-STATS, R3049000: the win-rate table here (`catalog::registered_win_rates()`) for states with no
/// snapshot.
pub fn register_win_rates(table: crate::win_rates::WinRateTable) {
    let table: &'static crate::win_rates::WinRateTable = Box::leak(Box::new(table));
    WIN_RATES_OVERRIDE.with(|cell| cell.set(Some(table)));
}

pub fn win_rates_override() -> Option<&'static crate::win_rates::WinRateTable> {
    WIN_RATES_OVERRIDE.with(Cell::get)
}

/// R1183004: code blocks by catalog id, sorted (`catalog::code_block_of`).
pub fn register_code_blocks(blocks: Vec<(&str, &str)>) {
    let mut owned: Vec<(&'static str, &'static str)> = blocks
        .into_iter()
        .map(|(id, code)| {
            let id: &'static str = Box::leak(id.to_string().into_boxed_str());
            let code: &'static str = Box::leak(code.to_string().into_boxed_str());
            (id, code)
        })
        .collect();
    owned.sort_by(|a, b| a.0.cmp(b.0));
    let blocks: crate::catalog::CodeBlocks = Box::leak(owned.into_boxed_slice());
    CODE_BLOCKS_OVERRIDE.with(|cell| cell.set(Some(blocks)));
}

pub fn code_blocks_override() -> Option<crate::catalog::CodeBlocks> {
    CODE_BLOCKS_OVERRIDE.with(Cell::get)
}

/// R767000: shipped catalogs (`catalog::shipped_catalog()`).
pub fn register_shipped(catalogs: Vec<crate::catalog::ShippedCatalog>) {
    let catalogs: &'static [crate::catalog::ShippedCatalog] = Box::leak(catalogs.into_boxed_slice());
    SHIPPED_OVERRIDE.with(|cell| cell.set(Some(catalogs)));
}

pub fn shipped_override() -> Option<&'static [crate::catalog::ShippedCatalog]> {
    SHIPPED_OVERRIDE.with(Cell::get)
}

/// R3538002: past definitions (`<card>@<version>`, oldest first) for `catalog::past_ids_of` and
/// `catalog::past_def`.
pub fn register_past_defs(defs: Vec<CardDef>) {
    let defs: &'static [CardDef] = Box::leak(defs.into_boxed_slice());
    PAST_DEFS_OVERRIDE.with(|cell| cell.set(Some(defs)));
}

pub fn past_defs_override() -> Option<&'static [CardDef]> {
    PAST_DEFS_OVERRIDE.with(Cell::get)
}

/// R1846000: fixture code lines for `catalog::card_metrics`, sorted, with the BUSTED and complicated lists
/// `crates/cards/build.rs` would compile.
pub fn register_code_lines(lines: Vec<(&str, usize)>) {
    let mut owned: Vec<(&'static str, usize)> = lines
        .into_iter()
        .map(|(id, count)| (&*Box::leak(id.to_string().into_boxed_str()), count))
        .collect();
    owned.sort_by(|a, b| a.0.cmp(b.0));
    let over = |threshold: usize| -> &'static [&'static str] {
        let ids: Vec<&'static str> = owned
            .iter()
            .filter(|(_, count)| *count > threshold)
            .map(|(id, _)| *id)
            .collect();
        Box::leak(ids.into_boxed_slice())
    };
    let metrics = crate::catalog::CardMetrics {
        busted: over(crate::config::BUSTED_CODE_LINES),
        complicated: over(crate::config::COMPLICATED_CODE_LINES),
        code_lines: Box::leak(owned.into_boxed_slice()),
        // #3116: no scripts.
        extra_turn_cards: &[],
    };
    CARD_METRICS_OVERRIDE.with(|cell| cell.set(Some(metrics)));
}

pub fn card_metrics_override() -> Option<crate::catalog::CardMetrics> {
    CARD_METRICS_OVERRIDE.with(Cell::get)
}

/// R1853001: Marketplace lots (`marketplace::marketplace_table`).
pub fn register_marketplace_table(table: &'static [crate::config::MarketLot]) {
    MARKETPLACE_TABLE_OVERRIDE.with(|cell| cell.set(Some(table)));
}

pub fn marketplace_table_override() -> Option<&'static [crate::config::MarketLot]> {
    MARKETPLACE_TABLE_OVERRIDE.with(Cell::get)
}

/// #1035: a thread's overrides for another thread to `install`, so a blocking pool reads the test's cards and
/// pool shift (#3117). Nothing is copied.
#[derive(Clone, Copy)]
pub struct ThreadOverrides {
    catalog: Option<&'static CardDefs>,
    catalog_version: Option<&'static str>,
    scripts: Option<&'static IndexMap<String, CardScripts>>,
    win_rates: Option<&'static crate::win_rates::WinRateTable>,
    code_blocks: Option<crate::catalog::CodeBlocks>,
    shipped: Option<&'static [crate::catalog::ShippedCatalog]>,
    past_defs: Option<&'static [CardDef]>,
    card_metrics: Option<crate::catalog::CardMetrics>,
    marketplace_table: Option<&'static [crate::config::MarketLot]>,
    pool_shift: usize,
}

impl ThreadOverrides {
    /// Installs these on the calling thread, clearing absent ones.
    pub fn install(self) {
        CATALOG_OVERRIDE.with(|cell| cell.set(self.catalog));
        CATALOG_VERSION_OVERRIDE.with(|cell| cell.set(self.catalog_version));
        SCRIPTS_OVERRIDE.with(|cell| cell.set(self.scripts));
        WIN_RATES_OVERRIDE.with(|cell| cell.set(self.win_rates));
        CODE_BLOCKS_OVERRIDE.with(|cell| cell.set(self.code_blocks));
        SHIPPED_OVERRIDE.with(|cell| cell.set(self.shipped));
        PAST_DEFS_OVERRIDE.with(|cell| cell.set(self.past_defs));
        CARD_METRICS_OVERRIDE.with(|cell| cell.set(self.card_metrics));
        MARKETPLACE_TABLE_OVERRIDE.with(|cell| cell.set(self.marketplace_table));
        crate::testkit::pool_probe::install_pool_shift(self.pool_shift);
    }
}

/// The calling thread's overrides.
pub fn thread_overrides() -> ThreadOverrides {
    ThreadOverrides {
        catalog: catalog_override(),
        catalog_version: catalog_version_override(),
        scripts: scripts_override(),
        win_rates: win_rates_override(),
        code_blocks: code_blocks_override(),
        shipped: shipped_override(),
        past_defs: past_defs_override(),
        card_metrics: card_metrics_override(),
        marketplace_table: marketplace_table_override(),
        pool_shift: crate::testkit::pool_probe::pool_shift(),
    }
}

/// Back to the production registries for this thread.
pub fn clear_overrides() {
    CATALOG_OVERRIDE.with(|cell| cell.set(None));
    CATALOG_VERSION_OVERRIDE.with(|cell| cell.set(None));
    SCRIPTS_OVERRIDE.with(|cell| cell.set(None));
    WIN_RATES_OVERRIDE.with(|cell| cell.set(None));
    CODE_BLOCKS_OVERRIDE.with(|cell| cell.set(None));
    SHIPPED_OVERRIDE.with(|cell| cell.set(None));
    PAST_DEFS_OVERRIDE.with(|cell| cell.set(None));
    CARD_METRICS_OVERRIDE.with(|cell| cell.set(None));
    MARKETPLACE_TABLE_OVERRIDE.with(|cell| cell.set(None));
}

// Public types

/// A string or a `CardInstance` held by id (def id for the message once gone), so a read's copy feeds the
/// next step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CardRef {
    Text(String),
    Instance { id: String, def_id: String },
}

impl From<&str> for CardRef {
    fn from(text: &str) -> CardRef {
        CardRef::Text(text.to_string())
    }
}

impl From<String> for CardRef {
    fn from(text: String) -> CardRef {
        CardRef::Text(text)
    }
}

impl From<&String> for CardRef {
    fn from(text: &String) -> CardRef {
        CardRef::Text(text.clone())
    }
}

impl From<CardInstance> for CardRef {
    fn from(card: CardInstance) -> CardRef {
        CardRef::Instance {
            id: card.id,
            def_id: card.def_id,
        }
    }
}

impl From<&CardInstance> for CardRef {
    fn from(card: &CardInstance) -> CardRef {
        CardRef::Instance {
            id: card.id.clone(),
            def_id: card.def_id.clone(),
        }
    }
}

/// A seat: `PlayerId::P1`, `"p1"`, or `()`/`None` for the active player.
pub trait SeatRef {
    fn seat_or(self, active: PlayerId) -> PlayerId;
}

impl SeatRef for PlayerId {
    fn seat_or(self, _active: PlayerId) -> PlayerId {
        self
    }
}

impl SeatRef for &str {
    fn seat_or(self, _active: PlayerId) -> PlayerId {
        match self {
            "p1" => PlayerId::P1,
            "p2" => PlayerId::P2,
            other => panic!("not a seat: {other:?} (a seat is \"p1\" or \"p2\")"),
        }
    }
}

impl SeatRef for Option<PlayerId> {
    fn seat_or(self, active: PlayerId) -> PlayerId {
        self.unwrap_or(active)
    }
}

impl SeatRef for () {
    fn seat_or(self, active: PlayerId) -> PlayerId {
        active
    }
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlayOptions {
    /// 1-based lane in the def's row; omitted, R64's leftmost free.
    #[serde(default)]
    pub zone: Option<i32>,
    /// `zone`'s row when not the def's: a Unit topping a carrier (C+ #33, R446).
    #[serde(default)]
    pub row: Option<Row>,
    /// R5238002: `zone`'s side (`"p1"`/`"p2"`); omitted, the player's.
    #[serde(default)]
    pub player: Option<PlayerId>,
    #[serde(default)]
    pub x: Option<i32>,
    #[serde(default)]
    pub embiggen: Option<bool>,
    /// R1086: equip onto the zone's host Unit.
    #[serde(default)]
    pub equip: Option<bool>,
    #[serde(default)]
    pub targets: Option<Vec<Selection>>,
    #[serde(default)]
    pub modes: Option<Vec<String>>,
    /// Tribute units (field references).
    #[serde(default)]
    pub tributes: Option<Vec<String>>,
    /// R783004: play face-down as a Trap by Cloaked (`cloaked`).
    #[serde(default)]
    pub face_down: Option<RevealAt>,
}

/// B3.2, R384: an Activate's choices travel in the action (R81); with no `ability`, `modes` or `tributes` the
/// harness sends the old alias `activatePower`, routed as `activate` (R43).
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ActivateOptions {
    #[serde(default)]
    pub targets: Option<Vec<Selection>>,
    #[serde(default)]
    pub ability: Option<String>,
    #[serde(default)]
    pub modes: Option<Vec<String>>,
    #[serde(default)]
    pub tributes: Option<Vec<String>>,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioOptions {
    #[serde(default)]
    pub seed: Option<String>,
    #[serde(default)]
    pub p1: Option<SideSetup>,
    #[serde(default)]
    pub p2: Option<SideSetup>,
    /// A number, so fractions and negatives are refused by name.
    #[serde(default)]
    pub turn: Option<f64>,
    #[serde(default)]
    pub active: Option<PlayerId>,
    /// R417: each seat's last board for C+ #29 (seat order).
    #[serde(default)]
    pub last_boards: Option<LastBoardInput>,
    /// R678: the two other games' boards a Glitch may lay down (seat order).
    #[serde(default)]
    pub glitch_boards: Option<LastBoardInput>,
    /// R3049000: the win-rate snapshot M #50 and M+ #2 read first.
    #[serde(default)]
    pub win_rates: Option<crate::win_rates::WinRateTable>,
}

// Card references

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Where {
    Any,
    Hand,
    Field,
}

fn is_instance_id(text: &str) -> bool {
    text.len() > 1 && text.starts_with('c') && text[1..].bytes().all(|byte| byte.is_ascii_digit())
}

fn registered() -> &'static CardDefs {
    crate::catalog::registered_catalog()
}

fn describe_instance(state: &GameState, card: &CardInstance) -> String {
    let name = registered()
        .get(&card.def_id)
        .map(|def| def.name.as_str())
        .or_else(|| {
            state
                .transient_defs
                .get(&card.def_id)
                .map(|def| def.name.as_str())
        })
        .or_else(|| crate::testkit::stand_in::stand_in_def(&card.def_id).map(|def| def.name.as_str()))
        .unwrap_or("?");
    format!(
        "{} {} \"{}\"{}",
        card.id,
        card.def_id,
        name,
        if card.radiant { " (radiant)" } else { "" }
    )
}

/// A side's instances in the header's scan order.
fn side_order(state: &GameState, player: PlayerId, scope: Where) -> Vec<&CardInstance> {
    let side = &state.players[player];
    let units: Vec<&CardInstance> = side.units.iter().flatten().flatten().collect();
    // B5 E21, R446: carried Units and buried backrow cards are on the field too.
    let mut backrow: Vec<&CardInstance> = side.backrow.iter().flatten().collect();
    backrow.extend(side.carried.iter().flatten().flatten());
    backrow.extend(side.backrow_piles.iter().flatten().flatten());
    match scope {
        Where::Hand => side.hand.iter().collect(),
        Where::Field => units.into_iter().chain(backrow).collect(),
        Where::Any => side
            .hand
            .iter()
            .chain(units)
            .chain(backrow)
            .chain(side.graveyard.iter())
            .chain(side.exile.iter())
            .chain(side.library.iter())
            .chain(side.resolving.iter())
            .collect(),
    }
}

fn search_order(state: &GameState, scope: Where) -> Vec<&CardInstance> {
    let active = state.active;
    let mut out = side_order(state, active, scope);
    out.extend(side_order(state, opponent_of(active), scope));
    out
}

fn where_label(scope: Where) -> &'static str {
    match scope {
        Where::Hand => "a hand",
        Where::Field => "the field",
        Where::Any => "any zone",
    }
}
// Setup (R8352000: the recipe is `crate::position`'s)

/// The scenario's position: its defaults filled in, its turn checked by name.
fn position_of(opts: &ScenarioOptions) -> Result<GamePosition, String> {
    let turn = match opts.turn {
        None => DEFAULT_TURN,
        Some(turn) if turn.is_finite() && turn.fract() == 0.0 && turn >= 0.0 => turn as i32,
        Some(turn) => {
            return Err(format!(
                "scenario: turn must be a non-negative integer, got {turn}"
            ));
        }
    };
    Ok(GamePosition {
        seed: opts.seed.clone().unwrap_or_else(|| DEFAULT_SEED.to_string()),
        rng_cursor: None,
        turn,
        active: opts.active.unwrap_or(PlayerId::P1),
        p1: opts.p1.clone().unwrap_or_default(),
        p2: opts.p2.clone().unwrap_or_default(),
    })
}

fn build_state(opts: &ScenarioOptions) -> Result<GameState, String> {
    let extras = BuildExtras {
        last_boards: opts.last_boards.clone(),
        glitch_boards: opts.glitch_boards.clone(),
        win_rates: opts.win_rates.clone(),
        skirmish: None,
    };
    crate::position::build_with(&position_of(opts)?, &extras)
}

// Refusals

fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<String>() {
        return text.clone();
    }
    if let Some(text) = payload.downcast_ref::<&str>() {
        return (*text).to_string();
    }
    String::from("(a panic with no message)")
}

/// A prompt's Mode options in offer order.
pub fn prompt_modes_of(pending: &PendingChoice) -> Vec<String> {
    pending
        .options
        .iter()
        .filter_map(|option| match &option.selection {
            Selection::Mode { option } => Some(option.clone()),
            _ => None,
        })
        .collect()
}

/// Whether `action` plays `card_id`.
pub fn is_play_of(action: &ActionBody, card_id: &str) -> bool {
    matches!(action, ActionBody::Play { instance_id, .. } if instance_id == card_id)
}

/// `seat`'s legal plays of `card_id` in `state`, in offer order.
pub fn plays_in(state: &GameState, seat: PlayerId, card_id: &str) -> Vec<ActionBody> {
    crate::reduce::legal_actions(state, seat)
        .into_iter()
        .filter(|action| is_play_of(action, card_id))
        .collect()
}

/// R8513000: the embiggen choices `seat`'s legal plays of `card_id` make (`true` Mighty), one of each, in offer
/// order.
pub fn embiggens_in(state: &GameState, seat: PlayerId, card_id: &str) -> Vec<bool> {
    let mut out: Vec<bool> = Vec::new();
    for action in plays_in(state, seat, card_id) {
        if let ActionBody::Play { embiggen, .. } = action
            && !out.contains(&(embiggen == Some(true)))
        {
            out.push(embiggen == Some(true));
        }
    }
    out
}

fn refusal_of(run: impl FnOnce()) -> Option<String> {
    match catch_unwind(AssertUnwindSafe(run)) {
        Ok(()) => None,
        Err(payload) => Some(panic_text(payload.as_ref())),
    }
}

/// Passes when `run` panics with `text`, for a call that is no step (`Scenario::expect_refused` takes
/// refusals).
pub fn expect_throw_with(run: impl FnOnce(), text: &str) {
    match refusal_of(run) {
        None => {
            panic!("expect_throw_with: the call ran through; it should have been refused with \"{text}\"")
        }
        Some(message) if !message.contains(text) => {
            panic!("expect_throw_with: the refusal \"{message}\" does not contain \"{text}\"")
        }
        Some(_) => {}
    }
}

/// The shared copy (#2023): `value`'s content, or a panic naming `what`.
pub fn must<T>(value: Option<T>, what: &str) -> T {
    value.unwrap_or_else(|| panic!("expected {what}"))
}

/// `items`, or a panic naming `what` when empty: a per-item loop passes on none (#3914).
pub fn nonempty<T>(items: Vec<T>, what: &str) -> Vec<T> {
    if items.is_empty() {
        panic!("expected at least one of {what}");
    }
    items
}

fn or_fail<T>(result: Result<T, String>) -> T {
    match result {
        Ok(value) => value,
        Err(message) => panic!("{message}"),
    }
}

/// `events` of `kind`, a `GameEventType` or its string; unknown strings panic, else a typo's `== 0` passes
/// (#3504).
fn of_kind(events: &[GameEvent], kind: impl ToString) -> Vec<&GameEvent> {
    let kind: GameEventType = or_fail(kind.to_string().parse());
    events.iter().filter(|event| event.event_type() == kind).collect()
}

/// `opts` (`json!({ … })` or `Value::Null`), typed.
fn options_of<T: DeserializeOwned + Default>(opts: Value, what: &str) -> T {
    if opts.is_null() {
        return T::default();
    }
    match serde_json::from_value::<T>(opts.clone()) {
        Ok(typed) => typed,
        Err(error) => panic!("{what}: the options {opts} do not read: {error}"),
    }
}

fn json_text<T: serde::Serialize + ?Sized>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

// The scenario

/// Live state and event log, with chaining steps, reads and assertions.
pub struct Scenario {
    current: GameState,
    log: Vec<GameEvent>,
    last: Vec<GameEvent>,
    step: u32,
    /// Set by `refuse` just before its panic, for `expect_refused`: other panics are no refusal (#1247).
    refused: bool,
    /// R4672000: the last action sent to `reduce`.
    last_action: Option<Action>,
}

impl Scenario {
    pub fn new(opts: &ScenarioOptions) -> Scenario {
        Scenario {
            current: or_fail(build_state(opts)),
            log: Vec::new(),
            last: Vec::new(),
            step: 0,
            refused: false,
            last_action: None,
        }
    }

    /// The live state.
    pub fn state(&self) -> &GameState {
        &self.current
    }

    /// The live state, editable between steps.
    pub fn state_mut(&mut self) -> &mut GameState {
        &mut self.current
    }

    /// Every event since setup, oldest first.
    pub fn events(&self) -> &[GameEvent] {
        &self.log
    }

    /// The last step's events.
    pub fn last_events(&self) -> &[GameEvent] {
        &self.last
    }

    /// The events of `kind` since setup (`of_kind`).
    pub fn events_of(&self, kind: impl ToString) -> Vec<GameEvent> {
        of_kind(&self.log, kind).into_iter().cloned().collect()
    }

    /// The last step's events of `kind`.
    pub fn last_events_of(&self, kind: impl ToString) -> Vec<GameEvent> {
        of_kind(&self.last, kind).into_iter().cloned().collect()
    }

    /// How many events of `kind` fired since setup.
    pub fn count(&self, kind: impl ToString) -> usize {
        of_kind(&self.log, kind).len()
    }

    /// How many events of `kind` the last step fired.
    pub fn last_count(&self, kind: impl ToString) -> usize {
        of_kind(&self.last, kind).len()
    }

    /// The seat's legal actions (§10.2); `()` is the active seat.
    pub fn offered(&self, player: impl SeatRef) -> Vec<ActionBody> {
        crate::reduce::legal_actions(&self.current, player.seat_or(self.current.active))
    }

    /// The owner's legal plays of the card in offer order (`plays_in` for other seats).
    pub fn plays_of(&self, card: impl Into<CardRef>) -> Vec<ActionBody> {
        let id = or_fail(self.resolve(&card.into(), Where::Any, "plays_of"));
        let card = self.live(&id);
        plays_in(&self.current, card.owner, &id)
    }

    /// Whether the card's owner may play it now.
    pub fn can_play(&self, card: impl Into<CardRef>) -> bool {
        !self.plays_of(card).is_empty()
    }

    /// The targets of the owner's legal plays of the card.
    pub fn play_targets(&self, card: impl Into<CardRef>) -> Vec<Selection> {
        self.plays_of(card)
            .into_iter()
            .flat_map(|play| match play {
                ActionBody::Play { targets, .. } => targets.unwrap_or_default(),
                _ => Vec::new(),
            })
            .collect()
    }

    /// The controller's legal activations of the card.
    pub fn activations_of(&self, card: impl Into<CardRef>) -> Vec<ActionBody> {
        let id = or_fail(self.resolve(&card.into(), Where::Any, "activations_of"));
        let card = self.live(&id);
        crate::reduce::legal_actions(&self.current, card.controller)
            .into_iter()
            .filter(|action| matches!(action, ActionBody::Activate { instance_id, .. } if *instance_id == id))
            .collect()
    }

    /// The controller's legal attacks with the unit.
    pub fn attacks_of(&self, card: impl Into<CardRef>) -> Vec<ActionBody> {
        let id = or_fail(self.resolve(&card.into(), Where::Any, "attacks_of"));
        let card = self.live(&id);
        crate::reduce::legal_actions(&self.current, card.controller)
            .into_iter()
            .filter(|action| matches!(action, ActionBody::Attack { attacker_id, .. } if *attacker_id == id))
            .collect()
    }

    /// The open prompt's Mode options in offer order; panics with none open.
    pub fn prompt_modes(&self) -> Vec<String> {
        let Some(pending) = self.current.pending.as_ref() else {
            panic!("prompt_modes: no prompt is open");
        };
        prompt_modes_of(pending)
    }

    // Refs

    /// A reference's live id, searched in `scope`.
    fn resolve(&self, reference: &CardRef, scope: Where, what: &str) -> Result<String, String> {
        let state = &self.current;

        let text = match reference {
            CardRef::Instance { id, def_id } => {
                let Some(live) = find_instance(state, id) else {
                    return Err(format!("{what}: {id} ({def_id}) is in no zone any more"));
                };
                let pool = search_order(state, scope);
                if !pool.iter().any(|card| card.id == live.id) {
                    return Err(format!(
                        "{what}: {} is not in {} — it is in {}",
                        describe_instance(state, live),
                        where_label(scope),
                        self.locate(&live.id)
                    ));
                }
                return Ok(live.id.clone());
            }
            CardRef::Text(text) => text,
        };

        let pool = search_order(state, scope);
        if is_instance_id(text)
            && let Some(by_id) = pool.iter().find(|card| card.id == *text)
        {
            return Ok(by_id.id.clone());
        }

        let def_ids = def_ids_for(state, text);
        if let Some(by_def) = pool.iter().find(|card| def_ids.contains(&card.def_id)) {
            return Ok(by_def.id.clone());
        }

        let listing: Vec<String> = pool.iter().map(|card| describe_instance(state, card)).collect();
        let listing = if listing.is_empty() {
            String::from("nothing")
        } else {
            listing.join(", ")
        };
        let known = if def_ids.is_empty() {
            String::new()
        } else {
            format!(" (that names {}, of which no copy is there)", def_ids.join(", "))
        };
        Err(format!(
            "{what}: nothing matching \"{text}\" is in {}{known}; found {listing}",
            where_label(scope)
        ))
    }

    /// "hand" | "library" | "graveyard" | "exile" | "resolving" | "field" | "gone".
    fn locate(&self, id: &str) -> &'static str {
        for player in PLAYER_IDS {
            let side = &self.current.players[player];
            if side.hand.iter().any(|card| card.id == id) {
                return "hand";
            }
            if side.library.iter().any(|card| card.id == id) {
                return "library";
            }
            if side.graveyard.iter().any(|card| card.id == id) {
                return "graveyard";
            }
            if side.exile.iter().any(|card| card.id == id) {
                return "exile";
            }
            if side.resolving.iter().any(|card| card.id == id) {
                return "resolving";
            }
            if side.units.iter().flatten().flatten().any(|card| card.id == id) {
                return "field";
            }
            if side.backrow.iter().flatten().any(|card| card.id == id) {
                return "field";
            }
            if side
                .backrow_piles
                .iter()
                .flatten()
                .flatten()
                .any(|card| card.id == id)
            {
                return "field";
            }
        }
        "gone"
    }

    /// A reference's id, even once the instance ceased to exist (R11).
    fn ref_id(&self, reference: &CardRef, zone: &str) -> Result<String, String> {
        let text = match reference {
            CardRef::Instance { id, .. } => return Ok(id.clone()),
            CardRef::Text(text) => text,
        };
        match self.resolve(reference, Where::Any, "expectInZone") {
            Ok(id) => Ok(id),
            Err(_) if is_instance_id(text) => Ok(text.clone()),
            Err(message) => {
                let hint = if zone == "gone" {
                    " — to assert \"gone\" pass the CardInstance you were handed, or its instance id (\"c7\")"
                } else {
                    ""
                };
                Err(format!("{message}{hint}"))
            }
        }
    }

    fn live(&self, id: &str) -> &CardInstance {
        match find_instance(&self.current, id) {
            Some(card) => card,
            None => panic!("{id} is in no zone any more"),
        }
    }

    pub fn card(&self, card: impl Into<CardRef>) -> &CardInstance {
        let id = or_fail(self.resolve(&card.into(), Where::Any, "card"));
        self.live(&id)
    }

    /// The live instance, editable.
    pub fn card_mut(&mut self, card: impl Into<CardRef>) -> &mut CardInstance {
        let id = or_fail(self.resolve(&card.into(), Where::Any, "card"));
        match find_instance_mut(&mut self.current, &id) {
            Some(card) => card,
            None => panic!("{id} is in no zone any more"),
        }
    }

    /// Fuses a new `food` into `card`, on the field, in a hand or a library; the card, itself still (R9157000).
    pub fn fuse_in(&mut self, card: impl Into<CardRef>, food: &str) -> CardInstance {
        let kept = self.card(card).clone();
        let gone = Zone::Gone { player: kept.owner };
        let food = new_instance(&mut self.current, food, kept.owner, gone);
        let on_field = kept.zone.z() == ZoneName::Field;
        let mut args = FuseArgs {
            ingredients: vec![food],
            ..FuseArgs::default()
        };
        *(if on_field {
            &mut args.target
        } else {
            &mut args.into
        }) = Some(kept);
        let mut events: Vec<GameEvent> = Vec::new();
        let mut rng = Rng::new(&self.current.seed, self.current.rng_cursor);
        let fused = fuse(
            &mut EngineSink::new(&mut self.current, &mut events, &mut rng),
            args,
        );
        self.current.rng_cursor = rng.cursor();
        or_fail(fused.ok_or_else(|| "nothing was fused".to_string()))
    }

    /// §10.4's computed view.
    pub fn stats(&self, card: impl Into<CardRef>) -> UnitView {
        let id = or_fail(self.resolve(&card.into(), Where::Any, "stats"));
        unit_view(&self.current, self.live(&id))
    }

    // Engine plumbing

    /// Via `reduce` with a fresh deterministic nonce, else its dedupe replays the last result.
    fn try_action(&mut self, body: ActionBody, player: PlayerId) -> Option<String> {
        self.step += 1;
        let action = Action::new(body, player, format!("h{}", self.step));
        let result = crate::reduce::reduce(&self.current, &action);
        if let Some(error) = result.error {
            return Some(error);
        }
        self.current = result.state;
        self.last = result.events.clone();
        self.log.extend(result.events);
        self.last_action = Some(action);
        self.check_prompt_places();
        None
    }

    /// I24 (R5718000) and I33 (R8688000), so each card's own tests catch them.
    fn check_prompt_places(&self) {
        if let Some(found) = crate::testkit::invariants::prompt_place_findings(&self.current).first() {
            panic!("{found}");
        }
        if let Some(found) = crate::testkit::invariants::card_option_findings(&self.current).first() {
            panic!("{found}");
        }
    }

    /// R4672000: the last action sent to `reduce`, as logged (`SummaryReader::step` reads answers off it);
    /// `None` after a direct call.
    pub fn last_action(&self) -> Option<&Action> {
        self.last_action.as_ref()
    }

    fn action(&mut self, body: ActionBody, player: PlayerId, what: &str) {
        if let Some(error) = self.try_action(body, player) {
            self.refuse(format!("{error} — {what}"));
        }
    }

    /// Panics with `message`, marked as a refusal.
    fn refuse(&mut self, message: String) -> ! {
        self.refused = true;
        panic!("{message}");
    }

    /// A direct engine call, threading the rng cursor like `reduce`; a panic in `run` logs nothing.
    fn direct(&mut self, run: impl FnOnce(&mut EngineSink<'_>)) {
        let mut events: Vec<GameEvent> = Vec::new();
        let mut rng = Rng::new(&self.current.seed, self.current.rng_cursor);
        {
            let mut sink = EngineSink::new(&mut self.current, &mut events, &mut rng);
            run(&mut sink);
        }
        self.current.rng_cursor = rng.cursor();
        self.last = events.clone();
        self.log.extend(events);
        self.last_action = None;
        self.check_prompt_places();
    }

    // Steps

    /// `opts`: `json!({ "zone"?, "row"?, "x"?, "embiggen"?, "equip"?, "targets"?, "modes"?,
    /// "tributes"?, "faceDown"? })`.
    pub fn play(&mut self, card: impl Into<CardRef>, opts: Value) -> &mut Scenario {
        let opts: PlayOptions = options_of(opts, "play");
        let id = or_fail(self.resolve(&card.into(), Where::Hand, "play"));
        let inst = self.live(&id).clone();
        let def = or_fail(def_of(&self.current, &inst.def_id));
        let what = format!("play {}", describe_instance(&self.current, &inst));

        let mut zone: Option<ZoneChoice> = None;
        if let Some(lane) = opts.zone {
            if def.type_ == CardType::Spell && opts.face_down.is_none() {
                panic!("{what}: a Spell takes no zone, and zone {lane} was given");
            }
            let row = opts.row.unwrap_or(if def.type_ == CardType::Unit {
                Row::Units
            } else {
                Row::Backrow
            });
            let size = row_size(row);
            if lane < 1 || lane > size {
                panic!(
                    "{what}: zone {lane} is out of range; {} lanes are 1..{size}",
                    row.as_str()
                );
            }
            zone = Some(ZoneChoice {
                row,
                lane,
                player: opts.player,
            });
        }

        let tributes: Option<Vec<String>> = opts.tributes.as_ref().map(|refs| {
            refs.iter()
                .map(|reference| {
                    or_fail(self.resolve(
                        &CardRef::from(reference),
                        Where::Field,
                        &format!("{what} (tribute)"),
                    ))
                })
                .collect()
        });

        self.action(
            ActionBody::Play {
                instance_id: inst.id.clone(),
                zone,
                x: opts.x,
                embiggen: opts.embiggen,
                equip: opts.equip,
                tributes,
                targets: opts.targets,
                modes: opts.modes,
                plague: None,
                face_down: opts.face_down,
            },
            inst.controller,
            &what,
        );
        self
    }

    /// `target`: a card reference or `"hero"` (enemy).
    pub fn attack(&mut self, attacker: impl Into<CardRef>, target: impl Into<CardRef>) -> &mut Scenario {
        let source_id = or_fail(self.resolve(&attacker.into(), Where::Field, "attack"));
        let source = self.live(&source_id).clone();
        let enemy = opponent_of(source.controller);
        let target_id = match target.into() {
            CardRef::Text(text) if text == "hero" => format!("hero-{}", enemy.as_str()),
            other => or_fail(self.resolve(&other, Where::Field, "attack (target)")),
        };
        let what = format!(
            "attack {} → {target_id}",
            describe_instance(&self.current, &source)
        );

        self.action(
            ActionBody::Attack {
                attacker_id: source.id.clone(),
                target_id,
            },
            source.controller,
            &what,
        );
        self
    }

    /// `selection`: a `Selection[]` (`json!([{ "pick": "none" }])`) or option strings (`to_selections`).
    pub fn answer(&mut self, selection: Value) -> &mut Scenario {
        let Some(pending) = self.current.pending.clone() else {
            panic!(
                "answer({}): no prompt is open (phase {}, turn {}, active {})",
                json_text(&selection),
                self.current.phase.as_str(),
                self.current.turn,
                self.current.active.as_str()
            );
        };
        let picks = match to_selections(&self.current, &selection, &pending) {
            Ok(picks) => picks,
            Err(Unreadable::NotOffered(message)) => self.refuse(message),
            Err(Unreadable::Malformed(message)) => panic!("{message}"),
        };
        let who = pending.player_id;
        let what = format!(
            "answer {} prompt {} with {}",
            pending.kind.as_str(),
            pending.id,
            json_text(&picks)
        );
        self.action(
            ActionBody::Answer {
                choice_id: pending.id.clone(),
                selection: picks,
            },
            who,
            &what,
        );
        self
    }

    /// A raw action with no step helper (`Emote`, MD-D29, R1127); refusal panics.
    pub fn act(&mut self, body: ActionBody, player: PlayerId, what: &str) -> &mut Scenario {
        self.action(body, player, what);
        self
    }

    pub fn end_turn(&mut self) -> &mut Scenario {
        let active = self.current.active;
        self.action(
            ActionBody::EndTurn,
            active,
            &format!("endTurn for {}", active.as_str()),
        );
        self
    }

    /// §19: makes this a game of Jlore Jlards, its shop dealt from the scenario's seed. The mana, hands and
    /// libraries set up stay; both sides start at 0 Valor and Prophet.
    pub fn jlards(&mut self) -> &mut Scenario {
        crate::jlards::open(&mut self.current, crate::jlards::JlardsSetup::default());
        for player in PLAYER_IDS {
            let side = &mut self.current.players[player];
            // What was set up is what the hand gave.
            side.resource_mana = Some(side.mana.current);
            side.mana.max = crate::mana::max_mana_for(side);
        }
        self
    }

    /// §19.3: a pile of `copies` of `def_id` at its printed cost, in place of any pile of it.
    pub fn stock(&mut self, def_id: &str, copies: i32) -> &mut Scenario {
        let price = crate::catalog::query_cost(crate::catalog::def_of(Some(&self.current), def_id));
        let jlards = must(
            self.current.jlards.as_mut(),
            "a game of Jlore Jlards (`jlards()`)",
        );
        jlards.piles.retain(|pile| pile.id != def_id);
        jlards.piles.push(crate::jlards::Pile {
            id: def_id.to_string(),
            kind: crate::jlards::PileKind::Draft,
            def_id: def_id.to_string(),
            left: copies,
            price,
            locked_through: None,
        });
        self
    }

    /// §19.4: sets `player`'s Valor and Prophet as they stand, owing no reward.
    pub fn set_valor(&mut self, player: PlayerId, valor: i32, prophet: i32) -> &mut Scenario {
        let jlards = must(
            self.current.jlards.as_mut(),
            "a game of Jlore Jlards (`jlards()`)",
        );
        let side = &mut jlards.sides[player];
        side.valor = valor;
        side.prophet = prophet;
        self
    }

    /// §19.3: the active player buys a copy from the pile `pile`; refusal panics.
    pub fn buy(&mut self, pile: &str, radiant: bool) -> &mut Scenario {
        let active = self.current.active;
        let body = ActionBody::Buy {
            pile: pile.to_string(),
            radiant: radiant.then_some(true),
        };
        self.action(body, active, &format!("buy {pile} for {}", active.as_str()));
        self
    }

    pub fn start_turn(&mut self) -> &mut Scenario {
        self.direct(|sink| {
            let active = sink.state.active;
            crate::turn::start_turn(sink, active);
        });
        self
    }

    pub fn switch_position(&mut self, card: impl Into<CardRef>) -> &mut Scenario {
        let id = or_fail(self.resolve(&card.into(), Where::Field, "switchPosition"));
        let unit = self.live(&id).clone();
        let what = format!("switchPosition {}", describe_instance(&self.current, &unit));
        self.action(
            ActionBody::SwitchPosition {
                instance_id: unit.id.clone(),
            },
            unit.controller,
            &what,
        );
        self
    }

    /// R1838000: the `trade` action; refusal panics.
    pub fn trade(&mut self, card: impl Into<CardRef>) -> &mut Scenario {
        let id = or_fail(self.resolve(&card.into(), Where::Hand, "trade"));
        let traded = self.live(&id).clone();
        let what = format!("trade {}", describe_instance(&self.current, &traded));
        self.action(
            ActionBody::Trade {
                instance_id: traded.id.clone(),
            },
            traded.owner,
            &what,
        );
        self
    }

    /// R7760020: the `disenchant` action; refusal panics.
    pub fn disenchant(&mut self, card: impl Into<CardRef>) -> &mut Scenario {
        let id = or_fail(self.resolve(&card.into(), Where::Hand, "disenchant"));
        let card = self.live(&id).clone();
        let what = format!("disenchant {}", describe_instance(&self.current, &card));
        self.action(
            ActionBody::Disenchant {
                instance_id: card.id.clone(),
            },
            card.owner,
            &what,
        );
        self
    }

    /// `opts`: `json!({ "targets"?, "ability"?, "modes"?, "tributes"? })`.
    pub fn activate(&mut self, card: impl Into<CardRef>, opts: Value) -> &mut Scenario {
        let opts: ActivateOptions = options_of(opts, "activate");
        let id = or_fail(self.resolve(&card.into(), Where::Field, "activate"));
        let source = self.live(&id).clone();
        let who = source.controller;
        let what = format!("activate {}", describe_instance(&self.current, &source));
        if opts.ability.is_some() || opts.modes.is_some() || opts.tributes.is_some() {
            let tributes: Option<Vec<String>> = opts.tributes.as_ref().map(|refs| {
                refs.iter()
                    .map(|reference| {
                        or_fail(self.resolve(
                            &CardRef::from(reference),
                            Where::Field,
                            &format!("{what} (tribute)"),
                        ))
                    })
                    .collect()
            });
            self.action(
                ActionBody::Activate {
                    instance_id: source.id.clone(),
                    ability: opts.ability,
                    targets: opts.targets,
                    modes: opts.modes,
                    tributes,
                },
                who,
                &what,
            );
            return self;
        }
        // R752: the `activatePower` alias.
        self.action(
            ActionBody::ActivatePower {
                instance_id: source.id.clone(),
                targets: opts.targets,
            },
            who,
            &what,
        );
        self
    }

    // Reads

    pub fn view(&self, player: impl SeatRef) -> PlayerView {
        let viewer = player.seat_or(self.current.active);
        crate::view_for::view_for(&self.current, viewer)
    }

    pub fn unit(&self, player: impl SeatRef, lane: i32) -> Option<CardInstance> {
        Scenario::check_lane("unit", Row::Units, lane);
        let player = player.seat_or(self.current.active);
        crate::zones::card_at(
            &self.current,
            ZoneSlot {
                player,
                row: Row::Units,
                lane,
            },
        )
        .cloned()
    }

    /// `Scenario::unit`, panicking on an empty lane (#1826).
    pub fn unit_at(&self, player: impl SeatRef, lane: i32) -> CardInstance {
        let seat = player.seat_or(self.current.active);
        self.unit(seat, lane)
            .unwrap_or_else(|| panic!("setup: {seat} should hold a unit in lane {lane}"))
    }

    pub fn backrow(&self, player: impl SeatRef, lane: i32) -> Option<CardInstance> {
        Scenario::check_lane("backrow", Row::Backrow, lane);
        let player = player.seat_or(self.current.active);
        crate::zones::card_at(
            &self.current,
            ZoneSlot {
                player,
                row: Row::Backrow,
                lane,
            },
        )
        .cloned()
    }

    pub fn hand(&self, player: impl SeatRef) -> Vec<CardInstance> {
        self.current.players[player.seat_or(self.current.active)]
            .hand
            .clone()
    }

    /// `zone`: "hand", "library", "graveyard", "exile".
    pub fn pile(&self, player: impl SeatRef, zone: &str) -> Vec<CardInstance> {
        let side = &self.current.players[player.seat_or(self.current.active)];
        match zone {
            "hand" => side.hand.clone(),
            "library" => side.library.clone(),
            "graveyard" => side.graveyard.clone(),
            "exile" => side.exile.clone(),
            other => {
                panic!("pile(): \"{other}\" is not a pile; piles are hand, library, graveyard and exile")
            }
        }
    }

    fn check_lane(what: &str, row: Row, lane: i32) {
        let size = row_size(row);
        if lane < 1 || lane > size {
            panic!(
                "{what}(): lane {lane} is out of range; {} lanes are 1..{size}",
                row.as_str()
            );
        }
    }

    // Assertions

    /// `zone`: "hand", "library", "graveyard", "exile", "field", "gone".
    pub fn expect_in_zone(&mut self, card: impl Into<CardRef>, zone: &str) -> &mut Scenario {
        let id = or_fail(self.ref_id(&card.into(), zone));
        let actual = self.locate(&id);
        let who = match find_instance(&self.current, &id) {
            None => id.clone(),
            Some(known) => describe_instance(&self.current, known),
        };
        if actual != zone {
            panic!("expectInZone: {who} should be in {zone} but is in {actual}");
        }
        self
    }

    /// `stats`: `json!({ "attack"?, "health"?, "maxHealth"? })`.
    pub fn expect_stats(&mut self, card: impl Into<CardRef>, stats: Value) -> &mut Scenario {
        let id = or_fail(self.resolve(&card.into(), Where::Any, "expectStats"));
        let inst = self.live(&id);
        let view = unit_view(&self.current, inst);
        let who = describe_instance(&self.current, inst);
        let seen = format!(
            "attack {}, health {}/{}, damage {}, buffs +{}/+{}",
            view.attack, view.health, view.max_health, inst.damage, inst.buffs.attack, inst.buffs.health
        );
        for (key, actual) in [
            ("attack", view.attack),
            ("health", view.health),
            ("maxHealth", view.max_health),
        ] {
            let Some(want) = stats.get(key).filter(|want| !want.is_null()) else {
                continue;
            };
            if want.as_i64() != Some(i64::from(actual)) {
                panic!("expectStats: {who} {key} should be {want} but is {actual} — {seen}");
            }
        }
        self
    }

    /// `types`: `json!(["cardPlayed", "summoned"])` or one string, a subsequence of the log.
    pub fn expect_events(&mut self, types: Value) -> &mut Scenario {
        let wanted: Vec<String> = match &types {
            Value::String(one) => vec![one.clone()],
            Value::Array(items) => items
                .iter()
                .map(|item| match item.as_str() {
                    Some(text) => text.to_string(),
                    None => panic!("expectEvents: {item} is not an event type"),
                })
                .collect(),
            other => panic!("expectEvents: {other} is not a list of event types"),
        };
        let seen: Vec<&str> = self.log.iter().map(|event| event.event_type().as_str()).collect();
        let mut at = 0;
        let mut missing: Vec<&str> = Vec::new();
        for kind in &wanted {
            match seen[at..].iter().position(|seen_kind| seen_kind == kind) {
                Some(found) => at += found + 1,
                None => {
                    missing.push(kind);
                    break;
                }
            }
        }
        if !missing.is_empty() {
            let log = if seen.is_empty() {
                String::from("nothing")
            } else {
                seen.join(", ")
            };
            panic!(
                "expectEvents: {} is not a subsequence of the log — the log holds {log}",
                wanted.join(" → ")
            );
        }
        self
    }

    pub fn expect_health(&mut self, player: impl SeatRef, health: i32) -> &mut Scenario {
        let player = player.seat_or(self.current.active);
        let actual = self.current.players[player].hero.health;
        if actual != health {
            panic!(
                "expectHealth: {}'s hero should be at {health} but is at {actual}",
                player.as_str()
            );
        }
        self
    }

    pub fn expect_mana(&mut self, player: impl SeatRef, current: i32) -> &mut Scenario {
        let player = player.seat_or(self.current.active);
        let mana = self.current.players[player].mana;
        if mana.current != current {
            panic!(
                "expectMana: {} should have {current} mana but has {} of {}",
                player.as_str(),
                mana.current,
                mana.max
            );
        }
        self
    }

    /// Panics unless the step is refused; the scenario continues from the untouched state.
    pub fn expect_refused(
        &mut self,
        step: impl for<'a> FnOnce(&'a mut Scenario) -> &'a mut Scenario,
    ) -> &mut Scenario {
        if self.refusal_in("expect_refused", step).is_none() {
            panic!("expect_refused: the step ran through; it should have been refused");
        }
        self
    }

    /// Refused, with `text` in the message.
    pub fn expect_refused_with(
        &mut self,
        step: impl for<'a> FnOnce(&'a mut Scenario) -> &'a mut Scenario,
        text: &str,
    ) -> &mut Scenario {
        match self.refusal_in("expect_refused_with", step) {
            None => panic!(
                "expect_refused_with: the step ran through; it should have been refused with \"{text}\""
            ),
            Some(message) if !message.contains(text) => {
                panic!("expect_refused_with: the refusal \"{message}\" does not contain \"{text}\"")
            }
            Some(_) => {}
        }
        self
    }

    /// The refusal `step` met; any panic `refuse` did not mark fails as itself.
    fn refusal_in(
        &mut self,
        helper: &str,
        step: impl for<'a> FnOnce(&'a mut Scenario) -> &'a mut Scenario,
    ) -> Option<String> {
        self.refused = false;
        let outcome = refusal_of(|| {
            step(&mut *self);
        });
        let refused = std::mem::take(&mut self.refused);
        let message = outcome?;
        if !refused {
            panic!(
                "{helper}: the step panicked, but neither `reduce` nor the open prompt refused it: {message}"
            );
        }
        Some(message)
    }
}

enum Unreadable {
    /// A pick not offered: a refusal.
    NotOffered(String),
    /// A wrong shape: the test's mistake.
    Malformed(String),
}

/// §10.6: an answer is a `Selection[]`; a string (or list) matches `state.pending.options` by `key`, `label`,
/// mode option, `instanceId`, its `defId`, case-insensitive label, then as a harness reference.
fn to_selections(
    state: &GameState,
    selection: &Value,
    pending: &PendingChoice,
) -> Result<Vec<Selection>, Unreadable> {
    match selection {
        Value::String(text) => Ok(vec![
            match_option(state, text, pending).map_err(Unreadable::NotOffered)?,
        ]),
        Value::Array(items) if items.is_empty() => Ok(Vec::new()),
        Value::Array(items) if items[0].is_string() => items
            .iter()
            .map(|item| match item.as_str() {
                Some(text) => match_option(state, text, pending).map_err(Unreadable::NotOffered),
                None => Err(Unreadable::Malformed(format!(
                    "answer: {item} is not a string, as the first pick was"
                ))),
            })
            .collect(),
        Value::Array(_) => serde_json::from_value::<Vec<Selection>>(selection.clone()).map_err(|error| {
            Unreadable::Malformed(format!("answer({selection}): not a list of selections: {error}"))
        }),
        other => Err(Unreadable::Malformed(format!(
            "answer({other}): an answer is a list of selections, a string or a list of strings"
        ))),
    }
}

fn match_option(state: &GameState, text: &str, pending: &PendingChoice) -> Result<Selection, String> {
    let instance_id_of = |pick: &Selection| -> Option<String> {
        match pick {
            Selection::Instance { instance_id } => Some(instance_id.clone()),
            _ => None,
        }
    };
    let def_id_of = |pick: &Selection| -> Option<String> {
        instance_id_of(pick).and_then(|id| find_instance(state, &id).map(|card| card.def_id.clone()))
    };
    let lower = text.to_lowercase();

    let tests: [&dyn Fn(&PromptOption) -> bool; 7] = [
        &|option: &PromptOption| option.key == text,
        &|option: &PromptOption| option.label == text,
        &|option: &PromptOption| matches!(&option.selection, Selection::Mode { option: mode } if mode == text),
        &|option: &PromptOption| instance_id_of(&option.selection).as_deref() == Some(text),
        &|option: &PromptOption| def_id_of(&option.selection).as_deref() == Some(text),
        &|option: &PromptOption| option.label.to_lowercase() == lower,
        &|option: &PromptOption| {
            let def_ids = def_ids_for(state, text);
            def_id_of(&option.selection).is_some_and(|def_id| def_ids.contains(&def_id))
        },
    ];

    for test in tests {
        if let Some(hit) = pending.options.iter().find(|&option| test(option)) {
            return Ok(hit.selection.clone());
        }
    }

    let listing: Vec<String> = pending
        .options
        .iter()
        .map(|option| format!("{} ({})", option.key, option.label))
        .collect();
    let listing = if listing.is_empty() {
        String::from("nothing")
    } else {
        listing.join(", ")
    };
    Err(format!(
        "answer(\"{text}\"): the {} prompt {} has no such option. Keys and labels on offer: {listing}. Pick {}..{}.",
        pending.kind.as_str(),
        pending.id,
        pending.min,
        pending.max
    ))
}

/// Build a scenario from `json!({ "p1": {…}, "p2": {…}, "seed"?, "turn"?, "active"?, "lastBoards"?,
/// "glitchBoards"?, "winRates"? })`; defaults in the file header.
pub fn scenario(opts: Value) -> Scenario {
    let opts: ScenarioOptions = options_of(opts, "scenario");
    Scenario::new(&opts)
}

#[cfg(test)]
mod tests {
    //! The harness's own tests (BUILD M4-T3), on script-indifferent cards (core-025, core-056, core-043,
    //! core-010, core-041, core-073) with no scripts installed (core-010's draw needs three earlier plays).
    //! Heroic Power (#98) tests `activate()`. A turn with nothing left auto-ends (§2.5), so tests crossing
    //! turns give both sides a move.

    use super::*;
    use crate::config::{HAND_CAP, MAX_MANA};
    use crate::mana::effective_cost;
    use crate::wire::{KeywordKind, Phase, Position, ZoneName};
    use serde_json::json;

    fn install_catalog() {
        if catalog_override().is_none() {
            let defs: CardDefs = serde_json::from_str(include_str!("../../../cards/catalog.json"))
                .expect("crates/cards/catalog.json parses as CardDefs");
            register_catalog(defs);
        }
    }

    fn scenario(opts: Value) -> Scenario {
        install_catalog();
        super::scenario(opts)
    }

    /// A unit to act with, so no turn auto-ends.
    fn anchor() -> Value {
        json!({ "def": "core-056", "lane": 5 })
    }

    /// In-hand `anchor()`: #10 costs 0, "always playable" (§8 row 10), so R82 never auto-ends the turn, with
    /// no `core-056` added to first-match lookups.
    const HAND_ANCHOR: &str = "core-010";

    /// A whole §3.2 Stack pile, top-first (§10.1).
    fn pile_at(s: &Scenario, player: PlayerId, lane: usize) -> Vec<CardInstance> {
        s.state().players[player].units[lane - 1]
            .clone()
            .unwrap_or_default()
    }

    fn def_ids(cards: &[CardInstance]) -> Vec<String> {
        cards.iter().map(|card| card.def_id.clone()).collect()
    }

    fn def_id_at(card: Option<CardInstance>) -> Option<String> {
        card.map(|card| card.def_id)
    }

    fn some(id: &str) -> Option<String> {
        Some(id.to_string())
    }

    #[test]
    fn register_shared_cards_copies_nothing_and_leaves_the_other_overrides() {
        let defs: &'static CardDefs = Box::leak(Box::default());
        let scripts: &'static IndexMap<String, CardScripts> = Box::leak(Box::default());
        let _shift = crate::testkit::pool_probe::hold_pool_shift(3);
        register_win_rates(Default::default());
        let rates = win_rates_override().expect("the table just registered");

        register_shared_cards(defs, scripts);

        assert!(std::ptr::eq(catalog_override().expect("a catalog"), defs));
        assert!(std::ptr::eq(scripts_override().expect("a registry"), scripts));
        assert_eq!(catalog_version_override(), Some("test"));
        assert_eq!(crate::catalog::catalog_version(), "test");
        assert!(std::ptr::eq(
            win_rates_override().expect("still registered"),
            rates
        ));
        assert_eq!(crate::testkit::pool_probe::pool_shift(), 3);
    }

    mod harness_setup {
        use super::*;

        #[test]
        fn places_hand_field_backrow_library_graveyard_and_exile_cards_in_the_right_zones() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": ["core-025", "core-010"],
                    "field": [{ "def": "core-043", "radiant": true }, { "def": "core-025", "position": "DEF", "damage": 3, "lane": 4 }],
                    "backrow": ["core-041", { "def": "core-073", "faceUp": true, "lane": 3 }],
                    "library": ["core-056", "core-002"],
                    "graveyard": ["core-005"],
                    "exile": ["core-016"],
                },
                "p2": { "field": ["core-056"] },
            }));

            assert_eq!(def_ids(&s.hand("p1")), ["core-025", "core-010"]);
            assert_eq!(def_ids(&s.pile("p1", "library")), ["core-056", "core-002"]);
            assert_eq!(def_ids(&s.pile("p1", "graveyard")), ["core-005"]);
            assert_eq!(def_ids(&s.pile("p1", "exile")), ["core-016"]);

            // §3.2: the pinned lane 4 stands.
            assert_eq!(def_id_at(s.unit("p1", 1)), some("core-043"));
            assert!(s.unit("p1", 2).is_none());
            assert_eq!(def_id_at(s.unit("p1", 4)), some("core-025"));
            assert_eq!(def_id_at(s.unit("p2", 1)), some("core-056"));

            s.expect_in_zone("core-010", "hand")
                .expect_in_zone("core-043", "field")
                .expect_in_zone("core-005", "graveyard")
                .expect_in_zone("core-016", "exile")
                .expect_in_zone("core-002", "library");
        }

        #[test]
        fn honors_radiant_position_damage_and_face_up() {
            let mut s = scenario(json!({
                "p1": {
                    "field": [{ "def": "core-043", "radiant": true }, { "def": "core-025", "position": "DEF", "damage": 3, "lane": 4 }],
                    "backrow": ["core-041", { "def": "core-073", "faceUp": true, "lane": 3 }],
                },
            }));

            // §10.4 layer 1: a Radiant instance prints its radiant face.
            assert_eq!(s.unit("p1", 1).map(|card| card.radiant), Some(true));
            s.expect_stats("core-043", json!({ "attack": 6, "maxHealth": 20, "health": 20 }));

            let seven = s.unit("p1", 4).expect("a unit in lane 4");
            assert_eq!(seven.position, Some(Position::Def));
            assert_eq!(seven.damage, 3);
            // §4.1: Defense Position adds Taunt and Armor +1.
            s.expect_stats(&seven, json!({ "attack": 7, "maxHealth": 7, "health": 4 }));
            assert_eq!(s.stats(&seven).armor, 8);
            assert!(
                s.stats(&seven)
                    .keywords
                    .iter()
                    .any(|keyword| keyword.kind() == KeywordKind::Taunt)
            );
            assert_eq!(s.stats(&seven).position, Position::Def);

            assert_eq!(def_id_at(s.backrow("p1", 1)), some("core-041"));
            assert_eq!(s.backrow("p1", 1).and_then(|card| card.face_up), None);
            assert_eq!(def_id_at(s.backrow("p1", 3)), some("core-073"));
            assert_eq!(s.backrow("p1", 3).and_then(|card| card.face_up), Some(true));
            assert!(s.backrow("p1", 2).is_none());
        }

        #[test]
        fn library_0_is_the_next_card_drawn() {
            let mut s =
                scenario(json!({ "p1": { "field": [anchor()], "library": ["core-056", "core-002"] } }));
            s.start_turn();
            assert_eq!(def_ids(&s.hand("p1")), ["core-056"]);
            assert_eq!(def_ids(&s.pile("p1", "library")), ["core-002"]);
        }

        #[test]
        fn starts_in_the_main_phase_with_the_asked_for_active_player_turn_mana_health_and_armor() {
            let mut s = scenario(
                json!({ "turn": 5, "active": "p2", "p1": { "health": 12, "armor": 2 }, "p2": { "mana": 1 } }),
            );

            assert_eq!(s.state().phase, Phase::Main);
            assert_eq!(s.state().active, PlayerId::P2);
            assert_eq!(s.state().turn, 5);
            // Turn 5, p2 active: p2 started 3 turns, p1 2 (§2.3).
            assert_eq!(s.state().players.p2.turns_started, 3);
            assert_eq!(s.state().players.p1.turns_started, 2);
            assert_eq!(s.state().players.p2.mana.max, 3);
            assert_eq!(s.state().players.p1.mana.max, 2);

            // §2.3: `mana` sets current only.
            s.expect_mana("p2", 1)
                .expect_mana("p1", 2)
                .expect_health("p1", 12)
                .expect_health("p2", 30);
            assert_eq!(s.state().players.p1.hero.armor, 2);
        }

        #[test]
        fn defaults_to_a_mid_game_board_with_the_active_side_at_max_mana() {
            let mut s = scenario(json!({}));
            assert_eq!(s.state().turn, DEFAULT_TURN);
            assert_eq!(s.state().active, PlayerId::P1);
            s.expect_mana("p1", MAX_MANA).expect_mana("p2", MAX_MANA - 1);
            assert_eq!(s.state().players.p1.mana.max, MAX_MANA);
            assert_eq!(s.state().players.p2.mana.max, MAX_MANA - 1);
            assert!(s.hand("p1").is_empty());
            assert!(s.events().is_empty());
            assert_eq!(s.state().rng_cursor, 0);
        }

        #[test]
        fn settles_the_board_once_so_a_unit_placed_at_lethal_damage_is_already_dead_s4_5() {
            let s = scenario(json!({ "p1": { "field": [{ "def": "core-043", "damage": 10 }, anchor()] } }));
            assert!(s.unit("p1", 1).is_none());
            assert_eq!(def_ids(&s.pile("p1", "graveyard")), ["core-043"]);
            assert!(s.events().is_empty());
        }

        #[test]
        fn throws_a_named_error_for_an_unknown_card_a_duplicate_lane_a_spell_and_a_wrong_row_card() {
            expect_throw_with(
                || {
                    scenario(json!({ "p1": { "hand": ["core-999"] } }));
                },
                "no catalog card matches \"core-999\"",
            );
            expect_throw_with(
                || {
                    scenario(
                        json!({ "p1": { "field": [{ "def": "core-025", "lane": 2 }, { "def": "core-056", "lane": 2 }] } }),
                    );
                },
                "two cards were given lane 2",
            );
            // §3.2: a Spell is never on the field.
            expect_throw_with(
                || {
                    scenario(json!({ "p1": { "field": ["core-010"] } }));
                },
                "is a Spell; a Spell is never on the field",
            );
            expect_throw_with(
                || {
                    scenario(json!({ "p1": { "backrow": [{ "def": "core-025", "row": "backrow" }] } }));
                },
                "the backrow holds Field Spells and Traps",
            );
            expect_throw_with(
                || {
                    scenario(json!({ "p1": { "field": [{ "def": "core-041", "row": "units" }] } }));
                },
                "the unit zones hold Units only",
            );
            // The wrong list is routed by type, not refused.
            assert_eq!(
                def_id_at(scenario(json!({ "p1": { "backrow": ["core-025"] } })).unit("p1", 1)),
                some("core-025")
            );
            expect_throw_with(
                || {
                    scenario(json!({ "p1": { "field": [{ "def": "core-025", "lane": 9 }] } }));
                },
                "lanes are 1..5",
            );
            expect_throw_with(
                || {
                    scenario(json!({ "p1": { "hand": [{ "def": "core-025", "defId": "core-056" }] } }));
                },
                "they are aliases, so give one",
            );
            expect_throw_with(
                || {
                    scenario(json!({ "p1": { "hand": [{ "radiant": true }] } }));
                },
                "needs `def` or `defId`",
            );
        }

        /// #6446: serde dropped an unread side key without a word, so a side given `units` instead of `field`
        /// started with no Unit and its test leant on a roll.
        #[test]
        fn refuses_a_side_key_it_does_not_read_by_name() {
            expect_throw_with(
                || {
                    scenario(json!({ "p2": { "units": ["core-025"] } }));
                },
                "unknown field `units`",
            );
        }

        #[test]
        fn takes_def_id_as_an_alias_of_def_and_radiant_in_any_zone() {
            let s = scenario(json!({
                "p1": {
                    "hand": [{ "defId": "core-025", "radiant": true }],
                    "library": [{ "defId": "core-043", "radiant": true }, "core-002"],
                    "graveyard": [{ "def": "core-005" }],
                    "field": [{ "defId": "core-056", "lane": 2 }],
                },
            }));
            assert_eq!(
                s.hand("p1").first().map(|card| card.def_id.clone()),
                some("core-025")
            );
            assert_eq!(s.hand("p1").first().map(|card| card.radiant), Some(true));
            // #21/#23 want a Radiant library top.
            assert_eq!(
                s.pile("p1", "library").first().map(|card| card.radiant),
                Some(true)
            );
            assert_eq!(
                s.pile("p1", "library").get(1).map(|card| card.radiant),
                Some(false)
            );
            assert_eq!(
                s.pile("p1", "graveyard").first().map(|card| card.def_id.clone()),
                some("core-005")
            );
            assert_eq!(def_id_at(s.unit("p1", 2)), some("core-056"));
        }

        #[test]
        fn routes_a_field_entry_by_its_defs_type_and_row_overrides_it() {
            // core-006, a Field Spell, goes to the backrow.
            let s = scenario(json!({
                "p1": {
                    "field": [{ "defId": "core-006", "row": "backrow", "lane": 1 }, { "defId": "core-025", "lane": 1 }],
                    "backrow": [{ "defId": "core-041", "lane": 2 }],
                },
            }));
            assert_eq!(def_id_at(s.backrow("p1", 1)), some("core-006"));
            assert_eq!(def_id_at(s.backrow("p1", 2)), some("core-041"));
            assert_eq!(def_id_at(s.unit("p1", 1)), some("core-025"));

            let implied = scenario(json!({ "p1": { "field": ["core-006", "core-025"] } }));
            assert_eq!(def_id_at(implied.backrow("p1", 1)), some("core-006"));
            assert_eq!(def_id_at(implied.unit("p1", 1)), some("core-025"));
        }

        #[test]
        fn s3_2_stack_true_buries_the_lanes_card_with_an_explicit_lane_or_the_entry_before_it() {
            let mut s = scenario(json!({
                "p1": {
                    "field": [
                        "core-043", // lane 1: the leftmost free zone
                        { "def": "core-025", "stack": true }, // no lane of its own: onto the entry before it
                        { "def": "core-056", "lane": 4 },
                        { "def": "core-025", "stack": true, "lane": 4 }, // an explicit lane: onto lane 4's card
                    ],
                },
            }));

            // Two piles, not four zones.
            assert_eq!(def_ids(&pile_at(&s, PlayerId::P1, 1)), ["core-025", "core-043"]);
            assert_eq!(def_ids(&pile_at(&s, PlayerId::P1, 4)), ["core-025", "core-056"]);
            assert!(s.unit("p1", 2).is_none());
            assert!(s.unit("p1", 3).is_none());
            assert!(s.unit("p1", 5).is_none());

            // `unit()` gives the top card, the one acting (§3.2).
            assert_eq!(def_id_at(s.unit("p1", 1)), some("core-025"));
            assert_eq!(def_id_at(s.unit("p1", 4)), some("core-025"));
            // R13: the buried card is still on the field.
            let buried = pile_at(&s, PlayerId::P1, 1)[1].clone();
            s.expect_in_zone(buried, "field");
        }

        #[test]
        fn s3_2_a_three_deep_pile_reads_top_first_so_the_list_reads_bottom_first() {
            let s = scenario(json!({
                "p1": {
                    "field": [
                        "core-043", // written first, so it is at the BOTTOM
                        { "def": "core-025", "stack": true },
                        { "def": "core-056", "stack": true }, // written last, so it is on TOP
                    ],
                },
            }));

            let pile = pile_at(&s, PlayerId::P1, 1);
            assert_eq!(def_ids(&pile), ["core-056", "core-025", "core-043"]);
            assert_eq!(def_id_at(s.unit("p1", 1)), some("core-056"));

            // Ids follow the list: bottom-first is id order.
            let bottom_first: Vec<u32> = pile
                .iter()
                .rev()
                .map(|card| card.id[1..].parse::<u32>().expect("an instance id is c<n>"))
                .collect();
            let mut ascending = bottom_first.clone();
            ascending.sort();
            assert_eq!(bottom_first, ascending);
        }

        #[test]
        fn s3_2_a_dormant_card_keeps_the_damage_and_position_the_setup_gave_it_r13() {
            let mut s = scenario(json!({
                "p1": {
                    "field": [
                        { "def": "core-043", "position": "DEF", "damage": 4 },
                        { "def": "core-025", "stack": true },
                    ],
                },
            }));

            let buried = pile_at(&s, PlayerId::P1, 1)[1].clone();
            assert_eq!(buried.def_id, "core-043");
            // R13: dormant keeps its damage and position.
            assert_eq!(buried.damage, 4);
            assert_eq!(buried.position, Some(Position::Def));
            assert_ne!(s.unit("p1", 1).map(|card| card.id), Some(buried.id.clone()));
            s.expect_in_zone(&buried, "field");
        }

        #[test]
        fn refuses_a_repeated_lane_without_stack_and_a_stack_over_nothing() {
            // The refusal names the fix, a §3.2 pile.
            expect_throw_with(
                || {
                    scenario(
                        json!({ "p1": { "field": [{ "def": "core-025", "lane": 2 }, { "def": "core-056", "lane": 2 }] } }),
                    );
                },
                "add `stack: true` to entry [1]",
            );

            // `stack: true` first: nothing under it, no lane.
            expect_throw_with(
                || {
                    scenario(json!({ "p1": { "field": [{ "def": "core-025", "stack": true }] } }));
                },
                "`stack: true` but lane ? holds nothing yet",
            );
            // Likewise with an empty lane: the buried card goes EARLIER.
            expect_throw_with(
                || {
                    scenario(
                        json!({ "p1": { "field": [{ "def": "core-025", "lane": 1 }, { "def": "core-056", "stack": true, "lane": 3 }] } }),
                    );
                },
                "`stack: true` but lane 3 holds nothing yet",
            );
        }

        #[test]
        fn b5_e21_builds_a_backrow_pile_the_later_entry_on_top_the_one_beneath_dormant_and_still_found_r13() {
            let mut s =
                scenario(json!({ "p1": { "backrow": ["core-084", { "def": "core-006", "stack": true }] } }));
            assert_eq!(def_id_at(s.backrow("p1", 1)), some("core-006"));
            assert!(s.backrow("p1", 2).is_none());
            let beneath = s.card("core-084").clone();
            let under: Vec<String> = crate::zones::beneath_at(
                s.state(),
                ZoneSlot {
                    player: PlayerId::P1,
                    row: Row::Backrow,
                    lane: 1,
                },
            )
            .iter()
            .map(|card| card.id.clone())
            .collect();
            assert_eq!(under, vec![beneath.id.clone()]);
            s.expect_in_zone(&beneath, "field");
        }

        #[test]
        fn seeds_s10_1s_instance_counters_and_leaves_them_empty_when_the_entry_says_nothing() {
            let s = scenario(json!({
                "p1": {
                    "field": [
                        { "def": "core-043", "counters": { "plague": 2 } }, // #91's plague counters
                        { "def": "core-025", "counters": { "grade": 3 }, "lane": 2 }, // #93's grade
                        { "def": "core-056", "lane": 3 },
                    ],
                },
            }));

            let counters =
                |lane: i32| serde_json::to_value(s.unit("p1", lane).map(|card| card.counters)).ok();
            assert_eq!(counters(1), Some(json!({ "plague": 2 })));
            assert_eq!(counters(2), Some(json!({ "grade": 3 })));
            assert_eq!(counters(3), Some(json!({})));
        }

        #[test]
        fn r78_seeds_cost_mod_and_cost_override_in_all_four_off_field_zones() {
            let s = scenario(json!({
                "p1": {
                    "hand": [{ "def": "core-025", "costMod": -1 }],
                    "library": [{ "def": "core-025", "costOverride": 0 }],
                    "graveyard": [{ "def": "core-025", "costMod": 2 }],
                    "exile": [{ "def": "core-025", "costOverride": 1, "costMod": -1 }],
                },
            }));
            let at = |zone: &str| -> CardInstance { s.pile("p1", zone)[0].clone() };
            let cost = |card: &CardInstance| effective_cost(s.state(), card, Default::default());

            // R65/R66 read the cost via `effective_cost`; core-025 prints 4.
            assert_eq!(at("hand").cost_mod, -1);
            assert_eq!(cost(&at("hand")), 3);
            assert_eq!(at("library").cost_override, Some(0));
            assert_eq!(cost(&at("library")), 0);
            assert_eq!(at("graveyard").cost_mod, 2);
            assert_eq!(cost(&at("graveyard")), 6);
            // Both layers at once.
            assert_eq!((at("exile").cost_mod, at("exile").cost_override), (-1, Some(1)));
            assert_eq!(cost(&at("exile")), 0);

            let bare = scenario(json!({ "p1": { "hand": ["core-025"] } }));
            let untouched = bare.hand("p1")[0].clone();
            assert_eq!(untouched.cost_mod, 0);
            assert_eq!(untouched.cost_override, None);
            assert_eq!(effective_cost(bare.state(), &untouched, Default::default()), 4);
        }

        #[test]
        fn honors_stats_override_s10_4_layer_1_r41() {
            let mut s = scenario(
                json!({ "p1": { "field": [{ "defId": "core-043", "statsOverride": { "attack": 3, "health": 3 } }] } }),
            );
            s.expect_stats("core-043", json!({ "attack": 3, "maxHealth": 3, "health": 3 }));
        }

        #[test]
        fn accepts_a_fixture_declared_as_const() {
            let fixture = json!({ "hand": ["core-025"], "field": [{ "defId": "core-056", "lane": 5 }] });
            let s = scenario(json!({ "p1": fixture }));
            assert_eq!(s.hand("p1").len(), 1);
            assert_eq!(def_id_at(s.unit("p1", 5)), some("core-056"));
        }
    }

    mod string_references {
        use super::*;

        #[test]
        fn resolves_a_catalog_id_a_s5_index_a_name_and_an_instance_id() {
            let s = scenario(json!({ "p1": { "field": [{ "def": "core-043", "lane": 2 }] } }));
            let inst = s.unit("p1", 2).expect("a unit in lane 2");
            assert_eq!(s.card("core-043").id, inst.id);
            assert_eq!(s.card("43").id, inst.id);
            assert_eq!(s.card("Big Felinor").id, inst.id);
            assert_eq!(s.card("big felinor").id, inst.id);
            assert_eq!(s.card(&inst.id).id, inst.id);
        }

        #[test]
        fn prefers_the_active_players_copy() {
            let s = scenario(
                json!({ "active": "p2", "p1": { "field": ["core-025"] }, "p2": { "field": ["core-025"] } }),
            );
            assert_eq!(s.card("core-025").controller, PlayerId::P2);
        }

        #[test]
        fn throws_a_diagnosable_error_when_nothing_matches() {
            let s = scenario(json!({ "p1": { "field": ["core-025"] } }));
            expect_throw_with(
                || {
                    s.card("core-056");
                },
                "nothing matching \"core-056\"",
            );
            expect_throw_with(
                || {
                    s.card("core-056");
                },
                "core-025",
            );
            expect_throw_with(
                || {
                    s.card("not-a-card");
                },
                "nothing matching \"not-a-card\"",
            );
        }

        #[test]
        fn re_resolves_a_stale_card_instance_by_its_id_across_a_reduce() {
            let mut s = scenario(json!({ "p1": { "hand": ["core-025"], "field": [anchor()] } }));
            let stale = s.hand("p1")[0].clone();
            s.play(&stale, json!({})); // `reduce` returned a new state, so `stale` is a copy of a dead card
            s.expect_in_zone(&stale, "field")
                .expect_stats(&stale, json!({ "attack": 7 }));
            assert_eq!(s.card(&stale).zone.z(), ZoneName::Field);
        }
    }

    mod play {
        use super::*;

        #[test]
        fn spends_mana_emits_card_played_and_summoned_and_puts_the_unit_in_the_leftmost_free_zone_r64() {
            let mut s = scenario(json!({ "p1": { "hand": ["core-025"], "field": [anchor()] } }));
            s.play("core-025", json!({}));
            s.expect_mana("p1", 1)
                .expect_events(json!(["cardPlayed", "summoned"]))
                .expect_in_zone("core-025", "field");
            assert_eq!(def_id_at(s.unit("p1", 1)), some("core-025"));
            assert_eq!(s.state().players.p1.turn_log.cards_played, 1);
        }

        #[test]
        fn takes_a_1_based_lane_through_zone() {
            let mut s = scenario(json!({ "p1": { "hand": ["core-025"], "field": [anchor()] } }));
            s.play("core-025", json!({ "zone": 3 }));
            assert_eq!(def_id_at(s.unit("p1", 3)), some("core-025"));
            assert!(s.unit("p1", 1).is_none());
        }

        #[test]
        fn sends_a_spell_to_the_graveyard_s10_5_step_7() {
            let mut s = scenario(json!({ "p1": { "hand": ["core-010"], "field": [anchor()] } }));
            s.play("core-010", json!({}));
            s.expect_in_zone("core-010", "graveyard")
                .expect_events(json!(["cardPlayed", "enteredGraveyard"]));
            assert!(s.unit("p1", 1).is_none());
        }

        #[test]
        fn throws_the_engines_own_refusal() {
            let mut poor =
                scenario(json!({ "p1": { "hand": ["core-025"], "mana": 3, "field": [anchor()] } }));
            poor.expect_refused_with(|s| s.play("core-025", json!({})), "more than your mana");
            // The refusal leaves the state alone.
            poor.expect_in_zone("core-025", "hand").expect_mana("p1", 3);

            // M4-T4: a card that costs more than all of it.
            let mut giga = scenario(json!({ "p1": { "hand": ["core-029"], "field": [anchor()] } }));
            giga.expect_refused_with(|s| s.play("core-029", json!({})), "costs 7, more than your mana");

            let mut full = scenario(json!({
                "p1": { "hand": ["core-025"], "field": ["core-056", "core-056", "core-056", "core-056", "core-056"] },
            }));
            full.expect_refused_with(|s| s.play("core-025", json!({})), "no free units zone");

            let mut taken = scenario(json!({ "p1": { "hand": ["core-025"], "field": [anchor()] } }));
            taken.expect_refused_with(|s| s.play("core-025", json!({ "zone": 5 })), "not open");

            // Harness argument and reference checks are no refusals (#1247).
            let mut wrong = scenario(json!({ "p1": { "hand": ["core-010"], "field": [anchor()] } }));
            expect_throw_with(
                || {
                    wrong.play("core-010", json!({ "zone": 1 }));
                },
                "a Spell takes no zone",
            );

            let mut absent = scenario(json!({ "p1": { "hand": ["core-025"], "field": [anchor()] } }));
            expect_throw_with(
                || {
                    absent.play("core-056", json!({}));
                },
                "nothing matching \"core-056\" is in a hand",
            );
        }

        #[test]
        fn refuses_a_play_on_the_other_players_turn() {
            let mut s = scenario(
                json!({ "p1": { "field": [anchor()] }, "p2": { "hand": ["core-025"], "field": [anchor()] } }),
            );
            s.expect_refused_with(|s| s.play("core-025", json!({})), "not your turn");
        }
    }

    mod attack {
        use super::*;

        #[test]
        fn hits_the_enemy_hero_through_hero_player() {
            // R82: the hand anchor stops the auto-end (and §2.4 fatigue) once the unit is exerted.
            let mut s = scenario(
                json!({ "p1": { "field": ["core-056"], "hand": [HAND_ANCHOR] }, "p2": { "health": 20 } }),
            );
            s.attack("core-056", "hero");
            // Jilliax is 3/2 Lifesteal: §4.4 step 8 heals p1 by 3.
            s.expect_health("p2", 17)
                .expect_health("p1", 33)
                .expect_events(json!(["attackDeclared", "damage", "healed"]));
        }

        #[test]
        fn resolves_a_unit_exchange_and_spends_the_exertion_s4_1_s4_3() {
            // R82: ALREADY ACTED holds only on p1's turn.
            let mut s = scenario(
                json!({ "p1": { "field": ["core-025"], "hand": [HAND_ANCHOR] }, "p2": { "field": ["core-056"] } }),
            );
            let target = s.unit("p2", 1).expect("p2's unit");
            s.attack("core-025", target);
            // Divine Shield eats the 7 (§4.4 step 1); Armor 7 stops the strike-back of 3 (step 2).
            s.expect_events(json!(["attackDeclared", "divineShieldLost"]))
                .expect_stats("core-025", json!({ "health": 7 }));
            let target = s.unit("p2", 1).expect("p2's unit");
            s.expect_stats(&target, json!({ "health": 2 }));
            s.expect_refused_with(|s| s.attack("core-025", target), "already acted");
        }

        #[test]
        fn enforces_taunt_s4_2_step_3() {
            let mut s = scenario(json!({ "p1": { "field": ["core-025"] }, "p2": { "field": ["core-056"] } }));
            s.expect_refused_with(|s| s.attack("core-025", "hero"), "Taunt");
        }
    }

    mod start_turn_and_end_turn {
        use super::*;

        #[test]
        fn start_turn_re_starts_the_active_players_turn_turn_plus_1_mana_refresh_triggers_one_draw() {
            let mut s =
                scenario(json!({ "p1": { "field": [anchor()], "library": ["core-002"], "mana": 1 } }));
            s.start_turn();

            assert_eq!(s.state().active, PlayerId::P1);
            assert_eq!(s.state().turn, DEFAULT_TURN + 1);
            assert_eq!(s.state().phase, Phase::Main);
            assert_eq!(s.state().players.p1.turns_started, 6);
            s.expect_mana("p1", MAX_MANA);
            assert_eq!(def_ids(&s.hand("p1")), ["core-002"]);
            s.expect_events(json!(["turnStarted", "manaChanged", "drawn", "addedToHand"]));
        }

        #[test]
        fn end_turn_hands_the_turn_to_the_opponent_and_two_end_turns_come_back_around() {
            let mut s = scenario(json!({
                "p1": { "field": [anchor()], "hand": ["core-010"] },
                "p2": { "field": [anchor()], "hand": ["core-010"] },
            }));
            s.end_turn();
            assert_eq!(s.state().active, PlayerId::P2);
            assert_eq!(s.state().turn, DEFAULT_TURN + 1);
            s.expect_events(json!(["turnEnded", "turnStarted"]));

            s.end_turn();
            assert_eq!(s.state().active, PlayerId::P1);
            assert_eq!(s.state().turn, DEFAULT_TURN + 2);
        }

        #[test]
        fn exertion_resets_at_the_controllers_own_turn_start_s4_1() {
            // R82: without the hand anchor it would read "it is not your turn".
            let mut s = scenario(
                json!({ "p1": { "field": ["core-056"], "hand": [HAND_ANCHOR] }, "p2": { "health": 20 } }),
            );
            s.attack("core-056", "hero");
            s.expect_refused_with(|s| s.attack("core-056", "hero"), "already acted");
            s.start_turn();
            s.attack("core-056", "hero");
            s.expect_health("p2", 14);
        }
    }

    mod answer {
        use super::*;

        #[test]
        fn throws_when_no_prompt_is_open_naming_the_phase_and_the_turn() {
            let mut s = scenario(json!({ "p1": { "field": [anchor()] } }));
            expect_throw_with(
                || {
                    s.answer(json!("anything"));
                },
                "no prompt is open",
            );
            expect_throw_with(
                || {
                    s.answer(json!([{ "pick": "none" }]));
                },
                "no prompt is open",
            );
        }

        // Prompt chains are card files' tests; `answer` rereads `state.pending` each call.
    }

    mod assertion_helpers_fail_loudly {
        use super::*;

        #[test]
        fn expect_in_zone() {
            let mut s = scenario(json!({ "p1": { "hand": ["core-025"], "field": [anchor()] } }));
            s.expect_in_zone("core-025", "hand");
            expect_throw_with(
                || {
                    s.expect_in_zone("core-025", "graveyard");
                },
                "should be in graveyard but is in hand",
            );
        }

        #[test]
        fn expect_in_zone_gone_for_a_card_that_ceased_to_exist_r11() {
            // Vanishing a token (#75, R11) needs scripts; this checks a live card is not "gone".
            let mut s = scenario(json!({ "p1": { "field": ["core-025", anchor()] } }));
            let unit = s.unit("p1", 1).expect("a unit in lane 1");
            expect_throw_with(
                || {
                    s.expect_in_zone(unit, "gone");
                },
                "should be in gone but is in field",
            );
        }

        #[test]
        fn expect_stats() {
            let mut s = scenario(json!({ "p1": { "field": ["core-025"] } }));
            s.expect_stats("core-025", json!({ "attack": 7, "health": 7, "maxHealth": 7 }));
            expect_throw_with(
                || {
                    s.expect_stats("core-025", json!({ "attack": 6 }));
                },
                "attack should be 6 but is 7",
            );
        }

        #[test]
        fn expect_events() {
            let mut s = scenario(json!({ "p1": { "hand": ["core-025"], "field": [anchor()] } }));
            s.play("core-025", json!({}));
            s.expect_events(json!(["cardPlayed", "summoned"]));
            // A subsequence: manaChanged sits between them.
            s.expect_events(json!(["manaChanged", "summoned"]));
            expect_throw_with(
                || {
                    s.expect_events(json!(["summoned", "cardPlayed"]));
                },
                "not a subsequence",
            );
            expect_throw_with(
                || {
                    s.expect_events(json!(["gameOver"]));
                },
                "not a subsequence",
            );
        }

        #[test]
        fn expect_health_and_expect_mana() {
            let mut s = scenario(json!({ "p1": { "health": 11, "mana": 2 } }));
            s.expect_health("p1", 11).expect_mana("p1", 2);
            expect_throw_with(
                || {
                    s.expect_health("p1", 30);
                },
                "should be at 30 but is at 11",
            );
            expect_throw_with(
                || {
                    s.expect_mana("p1", 4);
                },
                "should have 4 mana but has 2",
            );
        }

        #[test]
        fn unit_backrow_hand_and_pile() {
            let s = scenario(
                json!({ "p1": { "hand": ["core-010"], "field": [{ "def": "core-025", "lane": 2 }], "backrow": ["core-041"] } }),
            );
            assert_eq!(def_id_at(s.unit("p1", 2)), some("core-025"));
            assert!(s.unit("p1", 1).is_none());
            assert!(s.unit("p2", 2).is_none());
            assert_eq!(def_id_at(s.backrow("p1", 1)), some("core-041"));
            assert_eq!(def_ids(&s.hand("p1")), ["core-010"]);
            assert!(s.hand("p2").is_empty());
            assert_eq!(def_ids(&s.pile("p1", "hand")), ["core-010"]);
            expect_throw_with(
                || {
                    s.unit("p1", 6);
                },
                "lanes are 1..5",
            );
            expect_throw_with(
                || {
                    s.backrow("p1", 0);
                },
                "lanes are 1..5",
            );
        }

        #[test]
        fn every_step_returns_the_same_mutable_scenario_and_state_and_events_follow_it() {
            let mut s = scenario(json!({ "p1": { "hand": ["core-025"], "field": [anchor()] } }));
            let before = s.state().clone();
            let at: *const Scenario = &s;
            let played: *const Scenario = s.play("core-025", json!({}));
            assert!(std::ptr::eq(played, at));
            let checked: *const Scenario = s.expect_mana("p1", 1);
            assert!(std::ptr::eq(checked, at));
            assert_ne!(s.state(), &before);
            assert!(!s.last_events().is_empty());
            assert_eq!(s.events(), s.last_events()); // one step so far
            assert!(s.hand("p1").is_empty());
            assert!(std::hint::black_box(HAND_CAP) > 0);
        }
    }

    mod refusals {
        //! #1247: `expect_refused` and `expect_refused_with` fail on any panic but a refusal.
        use super::*;

        /// A hand-opened prompt (as `tests/rules/emotes.rs`), option "a".
        fn open_prompt(s: &mut Scenario) {
            let prompt: PendingChoice = serde_json::from_value(json!({
                "id": "q1",
                "playerId": "p1",
                "kind": "answer",
                "prompt": "test prompt",
                "options": [{ "key": "a", "label": "A", "selection": { "pick": "none" } }],
                "min": 1,
                "max": 1,
                "resume": { "defId": "core-025", "hook": "q", "step": "q", "radiant": false, "data": {} },
            }))
            .expect("a prompt literal reads as a PendingChoice");
            s.state_mut().pending = Some(prompt);
        }

        /// The helper's failure: the step's panic was no refusal.
        fn no_refusal(run: impl FnOnce()) -> String {
            let message = refusal_of(run).expect("the helper should have failed the test");
            assert!(
                message.contains("neither `reduce` nor the open prompt refused it"),
                "{message}"
            );
            message
        }

        #[test]
        fn expect_refused_fails_on_a_reference_that_matches_nothing_and_on_answer_with_no_prompt_open() {
            let mut s = scenario(json!({ "p1": { "hand": ["core-025"], "field": [anchor()] } }));
            let message = no_refusal(|| {
                s.expect_refused(|s| s.play("core-056", json!({})));
            });
            assert!(message.starts_with("expect_refused: "), "{message}");
            assert!(
                message.contains("nothing matching \"core-056\" is in a hand"),
                "{message}"
            );

            let message = no_refusal(|| {
                s.expect_refused(|s| s.answer(json!("anything")));
            });
            assert!(message.contains("no prompt is open"), "{message}");

            // A wrong-shaped answer is the test's mistake too.
            open_prompt(&mut s);
            let message = no_refusal(|| {
                s.expect_refused(|s| s.answer(json!(7)));
            });
            assert!(message.contains("an answer is a list of selections"), "{message}");
        }

        #[test]
        fn expect_refused_passes_on_a_reduce_refusal_and_on_an_answer_the_prompt_does_not_offer() {
            let mut s = scenario(json!({ "p1": { "hand": ["core-025"], "mana": 3, "field": [anchor()] } }));
            s.expect_refused(|s| s.play("core-025", json!({})));
            s.expect_in_zone("core-025", "hand").expect_mana("p1", 3);

            open_prompt(&mut s);
            s.expect_refused(|s| s.answer(json!("b")));
            assert!(s.state().pending.is_some(), "the prompt is still open");
        }

        #[test]
        fn expect_refused_with_fails_on_a_panic_that_is_no_refusal_even_when_it_holds_the_words() {
            let mut s = scenario(json!({ "p1": { "hand": ["core-025"], "field": [anchor()] } }));
            let message = no_refusal(|| {
                s.expect_refused_with(|s| s.play("core-056", json!({})), "nothing matching");
            });
            assert!(message.starts_with("expect_refused_with: "), "{message}");
            assert!(
                message.contains("nothing matching \"core-056\" is in a hand"),
                "{message}"
            );

            let message = no_refusal(|| {
                s.expect_refused_with(|s| s.answer(json!("anything")), "no prompt is open");
            });
            assert!(message.contains("no prompt is open"), "{message}");
        }

        #[test]
        fn expect_refused_with_passes_on_a_reduce_refusal_and_on_an_answer_the_prompt_does_not_offer() {
            let mut s = scenario(json!({ "p1": { "hand": ["core-025"], "mana": 3, "field": [anchor()] } }));
            s.expect_refused_with(|s| s.play("core-025", json!({})), "more than your mana");

            open_prompt(&mut s);
            s.expect_refused_with(|s| s.answer(json!("b")), "has no such option");
            // A refusal lacking the words still fails.
            expect_throw_with(
                || {
                    s.expect_refused_with(|s| s.answer(json!("b")), "Taunt");
                },
                "does not contain \"Taunt\"",
            );
        }
    }

    mod determinism {
        use super::*;

        fn steps(seed: &str) -> Scenario {
            let mut s = scenario(json!({
                "seed": seed,
                "p1": { "field": [{ "def": "core-056", "lane": 5 }], "hand": ["core-025"], "library": ["core-002"] },
                "p2": { "field": ["core-056"], "hand": ["core-010"] },
            }));
            let attacker = s.unit("p1", 5).expect("p1's lane 5");
            let defender = s.unit("p2", 1).expect("p2's lane 1");
            s.play("core-025", json!({}))
                .attack(attacker, defender)
                .start_turn();
            s
        }

        fn text<T: serde::Serialize + ?Sized>(value: &T) -> String {
            serde_json::to_string(value).expect("serializes")
        }

        #[test]
        fn the_same_seed_and_the_same_steps_give_identical_event_logs_and_identical_rng_cursor() {
            let a = steps("seed-alpha");
            let b = steps("seed-alpha");
            assert_eq!(text(a.events()), text(b.events()));
            assert_eq!(a.state().rng_cursor, b.state().rng_cursor);
            assert_eq!(text(a.state()), text(b.state()));
        }

        #[test]
        fn the_rng_cursor_is_threaded_and_nothing_reachable_consumes_rng_yet() {
            // No rng draws (no shuffle, no script), so the cursor stays 0: a cross-seed difference
            // cannot show.
            let a = steps("seed-alpha");
            let b = steps("seed-beta");
            assert_eq!(a.state().rng_cursor, 0);
            assert_eq!(b.state().rng_cursor, 0);
            assert_eq!(text(a.events()), text(b.events()));
        }
    }

    mod view {
        use super::*;

        #[test]
        fn reports_the_viewer_the_turn_and_the_phase() {
            let s = scenario(json!({ "turn": 5, "active": "p2", "p1": { "field": ["core-025"] } }));
            let view = serde_json::to_value(s.view("p1")).expect("a view serializes");
            assert_eq!(view["viewer"], "p1");
            assert_eq!(view["you"]["player"], "p1");
            assert_eq!(view["opponent"]["player"], "p2");
            assert_eq!(view["turn"], 5);
            assert_eq!(view["active"], "p2");
            assert_eq!(view["phase"], "main");
            assert_eq!(s.view(()).viewer, PlayerId::P2); // defaults to the active player
        }

        #[test]
        fn never_leaks_the_other_sides_hand_s10_8() {
            let s = scenario(
                json!({ "p1": { "hand": ["core-025"] }, "p2": { "hand": ["core-043", "core-010"] } }),
            );
            let view = serde_json::to_value(s.view("p1")).expect("a view serializes");
            assert!(view["you"]["hand"].is_array());
            assert!(!view["opponent"]["hand"].is_array());
            assert!(!view["opponent"]["hand"].to_string().contains("core-043"));
            assert!(!view["opponent"].to_string().contains("core-010"));
            assert_eq!(view["opponent"]["hand"], json!({ "count": 2 }));
        }
    }

    /// Shared reads (#1826, #2023).
    mod shared_reads {
        use super::*;
        use crate::testkit::pick;

        fn board() -> Scenario {
            scenario(json!({ "p1": { "field": ["core-043"] }, "p2": { "field": ["core-056"] } }))
        }

        #[test]
        fn unit_at_reads_a_filled_lane_and_fails_loudly_on_an_empty_one() {
            let s = board();
            assert_eq!(s.unit_at("p1", 1).def_id, "core-043");
            assert_eq!(s.unit_at(PlayerId::P2, 1), s.unit("p2", 1).expect("p2's lane 1"));
            expect_throw_with(
                || {
                    s.unit_at("p1", 2);
                },
                "should hold a unit in lane 2",
            );
        }

        #[test]
        fn must_hands_back_the_value_and_fails_loudly_naming_what_is_missing() {
            let s = board();
            assert_eq!(must(s.unit("p1", 1), "p1's unit in lane 1").def_id, "core-043");
            expect_throw_with(
                || {
                    must(s.unit("p1", 2), "p1's unit in lane 2");
                },
                "expected p1's unit in lane 2",
            );
        }

        #[test]
        fn nonempty_hands_back_the_items_and_fails_loudly_naming_what_is_missing() {
            assert_eq!(nonempty(vec![1, 2], "the numbers"), [1, 2]);
            expect_throw_with(
                || {
                    nonempty(Vec::<i32>::new(), "the cards the Spell drew");
                },
                "expected at least one of the cards the Spell drew",
            );
        }

        #[test]
        fn every_pick_builder_is_the_one_instance_selection() {
            let s = board();
            let unit = s.unit_at("p1", 1);
            let one = json!([{ "pick": "instance", "instanceId": unit.id }]);
            assert_eq!(pick::id(&unit.id), one);
            assert_eq!(pick::instance(&unit), one);
            assert_eq!(pick::card(&s, "core-043"), one);
            assert_eq!(pick::unit_at(&s, "p1", 1), one);
        }

        #[test]
        fn pick_mode_is_the_one_mode_selection() {
            assert_eq!(pick::mode("a"), json!([{ "pick": "mode", "option": "a" }]));
            assert_eq!(pick::mode(String::from("a")), pick::mode("a"));
        }

        /// Prompt options: Mode "x", a non-Mode one, Mode "y".
        fn prompt_with_modes() -> Scenario {
            let mut s = board();
            let prompt: PendingChoice = serde_json::from_value(json!({
                "id": "q1",
                "playerId": "p1",
                "kind": "answer",
                "prompt": "test prompt",
                "options": [
                    { "key": "1", "label": "X", "selection": { "pick": "mode", "option": "x" } },
                    { "key": "2", "label": "N", "selection": { "pick": "none" } },
                    { "key": "3", "label": "Y", "selection": { "pick": "mode", "option": "y" } },
                ],
                "min": 1,
                "max": 1,
                "resume": { "defId": "core-025", "hook": "q", "step": "q", "radiant": false, "data": {} },
            }))
            .expect("a prompt literal reads as a PendingChoice");
            s.state_mut().pending = Some(prompt);
            s
        }

        #[test]
        fn prompt_modes_keeps_only_mode_options_in_offered_order() {
            let s = prompt_with_modes();
            assert_eq!(s.prompt_modes(), ["x", "y"]);
            let pending = s.state().pending.as_ref().expect("the prompt is open");
            assert_eq!(prompt_modes_of(pending), ["x", "y"]);
        }

        #[test]
        fn instance_ids_keeps_the_instance_picks_in_order() {
            let selections = [
                Selection::Instance {
                    instance_id: String::from("c1"),
                },
                Selection::Hero { player: PlayerId::P2 },
                Selection::Mode {
                    option: String::from("a"),
                },
                Selection::Instance {
                    instance_id: String::from("c2"),
                },
            ];
            assert_eq!(pick::instance_ids(&selections), ["c1", "c2"]);
            assert!(pick::instance_ids(&[]).is_empty());
        }

        #[test]
        fn prompt_modes_panics_naming_the_missing_prompt() {
            let s = board();
            expect_throw_with(
                || {
                    s.prompt_modes();
                },
                "no prompt is open",
            );
        }
    }

    /// Shared event and action queries (#3504).
    mod event_and_action_queries {
        use super::*;

        /// p1 plays a unit, then the free spell; units on both sides stop auto-ends.
        fn after_two_plays() -> Scenario {
            let mut s = scenario(json!({
                "p1": { "hand": ["core-025", "core-010"], "field": [anchor()] },
                "p2": { "hand": [HAND_ANCHOR], "field": [anchor()] },
            }));
            s.play("core-025", json!({}));
            s.play("core-010", json!({}));
            s
        }

        fn by_hand(events: &[GameEvent], kind: GameEventType) -> Vec<GameEvent> {
            events
                .iter()
                .filter(|event| event.event_type() == kind)
                .cloned()
                .collect()
        }

        #[test]
        fn count_and_events_of_read_every_event_since_setup_by_type_or_its_string() {
            let s = after_two_plays();
            assert_eq!(s.count(GameEventType::CardPlayed), 2);
            assert_eq!(s.count("cardPlayed"), 2);
            assert_eq!(s.count(GameEventType::Summoned), 1);
            assert_eq!(s.count(GameEventType::Destroyed), 0);
            let played = by_hand(s.events(), GameEventType::CardPlayed);
            assert_eq!(s.events_of(GameEventType::CardPlayed), played);
            assert_eq!(s.events_of("cardPlayed"), played);
            assert!(s.events_of(GameEventType::Destroyed).is_empty());
        }

        #[test]
        fn last_count_and_last_events_of_read_the_latest_step_only() {
            let mut s = after_two_plays();
            assert_eq!(s.last_count(GameEventType::CardPlayed), 1);
            assert_eq!(s.last_count("summoned"), 0);
            assert_eq!(s.last_count(GameEventType::EnteredGraveyard), 1);
            assert_eq!(
                s.last_events_of("cardPlayed"),
                by_hand(s.last_events(), GameEventType::CardPlayed)
            );

            s.end_turn();
            assert_eq!(s.last_count(GameEventType::CardPlayed), 0);
            assert_eq!(s.last_count(GameEventType::TurnEnded), 1);
            assert_eq!(s.count(GameEventType::CardPlayed), 2);

            let fresh = scenario(json!({ "p1": { "field": [anchor()] } }));
            assert_eq!(fresh.count("cardPlayed"), 0);
            assert_eq!(fresh.last_count("cardPlayed"), 0);
            assert!(fresh.events_of("cardPlayed").is_empty());
            assert!(fresh.last_events_of("cardPlayed").is_empty());
        }

        #[test]
        fn a_string_naming_no_event_type_fails_loudly() {
            let s = after_two_plays();
            expect_throw_with(
                || {
                    s.count("notAnEvent");
                },
                "not a GameEventType",
            );
            expect_throw_with(
                || {
                    s.last_count("notAnEvent");
                },
                "not a GameEventType",
            );
            expect_throw_with(
                || {
                    s.events_of("notAnEvent");
                },
                "not a GameEventType",
            );
            expect_throw_with(
                || {
                    s.last_events_of("notAnEvent");
                },
                "not a GameEventType",
            );
        }

        #[test]
        fn offered_is_the_seats_legal_actions_in_the_live_state() {
            let mut s = scenario(json!({
                "p1": { "hand": ["core-025"], "field": [anchor()] },
                "p2": { "field": [anchor()] },
            }));
            let unit = s.card("core-025").id.clone();
            let mine = s.offered(PlayerId::P1);
            assert_eq!(mine, crate::reduce::legal_actions(s.state(), PlayerId::P1));
            assert!(mine.iter().any(
                |action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == unit)
            ));
            assert!(mine.contains(&ActionBody::EndTurn));
            assert_eq!(s.offered("p1"), mine);
            assert_eq!(s.offered(()), mine);

            let theirs = s.offered("p2");
            assert!(theirs.contains(&ActionBody::Concede));
            assert!(!theirs.contains(&ActionBody::EndTurn));
            assert!(
                !theirs
                    .iter()
                    .any(|action| matches!(action, ActionBody::Play { .. }))
            );

            s.play("core-025", json!({}));
            assert!(!s.offered("p1").iter().any(
                |action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == unit)
            ));
        }

        #[test]
        fn plays_of_and_can_play_read_one_cards_plays_for_its_owner() {
            let mut s = scenario(json!({
                "p1": { "hand": ["core-025", "core-010"], "field": [anchor()] },
                "p2": { "hand": [HAND_ANCHOR], "field": [anchor()] },
            }));
            let id = s.card("core-025").id.clone();
            let plays = s.plays_of("core-025");
            assert!(!plays.is_empty());
            assert!(plays.iter().all(|play| is_play_of(play, &id)));
            let by_hand: Vec<ActionBody> = s
                .offered(PlayerId::P1)
                .into_iter()
                .filter(|action| is_play_of(action, &id))
                .collect();
            assert_eq!(plays, by_hand);
            assert_eq!(plays, plays_in(s.state(), PlayerId::P1, &id));
            assert!(plays_in(s.state(), PlayerId::P2, &id).is_empty());
            assert!(s.can_play("core-025"));
            assert!(!s.can_play(s.hand("p2")[0].clone()));
            assert!(s.play_targets("core-025").is_empty());

            s.state_mut().players[PlayerId::P1].mana.current = 3;
            assert!(!s.can_play("core-025"));
            assert!(s.can_play("core-010"));
        }

        #[test]
        fn attacks_of_and_activations_of_read_one_units_actions_for_its_controller() {
            let s = scenario(json!({
                "p1": { "field": ["core-025", anchor()] },
                "p2": { "field": [anchor()] },
            }));
            let unit = s.unit_at("p1", 5);
            let attacks = s.attacks_of(&unit);
            assert!(!attacks.is_empty());
            let by_unit = |action: &ActionBody| matches!(action, ActionBody::Attack { attacker_id, .. } if *attacker_id == unit.id);
            assert!(attacks.iter().all(by_unit));
            let by_hand: Vec<ActionBody> = s
                .offered("p1")
                .into_iter()
                .filter(|action| by_unit(action))
                .collect();
            assert_eq!(attacks, by_hand);
            assert!(s.attacks_of(s.unit_at("p2", 5)).is_empty());
            assert!(s.activations_of(&unit).is_empty());
        }
    }
}
