//! The card catalog is static data shipped with the client (§9.4), so the engine reads it from a
//! registry, a `OnceLock` set once by `register_catalog` (SURFACE §3, §6.6, §8): a mutable static
//! would let one game see another's cards when the tools run games on many threads. GameState stays
//! serializable; its fused and crafted definitions (`transient_defs`) win over the registry, and a
//! digest id's ingredients (R468) are read off its fused definition, so those readers take the state.
//!
//! R767000: a replay folds under the catalog version its game was played on (`with_shipped`, for one
//! call on the calling thread); every reader here and `scripts::registered_entry` answer from it first.
//! R1329000: so does every compiled table the engine reads while it folds, or a ruling says why not;
//! the code blocks (no final hash holds them) and code lines (no card reads a count) stay the build's.
//! R2173000 (R1846003's obligation): the BUSTED and complicated lists (R1846000) answer from the shipped
//! catalog when its version kept lists of its own, else from the build's, which no game on it could read.

use std::cell::Cell;
use std::cmp::Ordering;
use std::sync::OnceLock;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::config::{
    CRAFT_ID_PREFIX, DORMANT_STARSHIP_DEF_ID, GLITCH_DEF_ID, GLITCH_ODDS_DENOMINATOR,
    GLITCH_ODDS_PER_SYSTEM_PLAY, GRAPE_ODDS, POOL_TOKEN_TAGS, RollOdds, UNIQUE_RANDOM_DRAWS,
};
use crate::rng::Rng;
use crate::script::CardScripts;
use crate::state::GameState;
use crate::wire::{
    AttackHealth, CATALOG_SETS, CardCost, CardDef, CardDefs, CardTier, CardType, CostRange, FusedIngredient,
    KeywordKind, OneOrMany, Rarity, SetName, Tag, TargetAim, has_keyword, set_ships, string_union,
};

/// A hasher for the registries' card ids: short strings looked up thousands of times a turn, where
/// SipHash's defense against chosen keys buys nothing (the keys are the catalog's own). A map's
/// iteration order is its insertion order whatever its hasher, so this changes speed and nothing else.
#[derive(Default, Clone, Copy)]
pub struct IdHasher(u64);

impl IdHasher {
    fn mix(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

impl std::hash::Hasher for IdHasher {
    fn write(&mut self, bytes: &[u8]) {
        let mut words = bytes.chunks_exact(8);
        for word in &mut words {
            let mut eight = [0u8; 8];
            eight.copy_from_slice(word);
            self.mix(u64::from_le_bytes(eight));
        }
        let rest = words.remainder();
        if !rest.is_empty() {
            let mut eight = [0u8; 8];
            eight[..rest.len()].copy_from_slice(rest);
            // The remainder's length in the top byte, which its at most seven bytes leave empty.
            eight[7] = rest.len() as u8;
            self.mix(u64::from_le_bytes(eight));
        }
    }
    fn write_u8(&mut self, byte: u8) {
        self.mix(u64::from(byte));
    }
    fn write_usize(&mut self, word: usize) {
        self.mix(word as u64);
    }
    fn write_u64(&mut self, word: u64) {
        self.mix(word);
    }
    /// splitmix64's finaliser, so the low bits a table indexes by depend on every byte.
    fn finish(&self) -> u64 {
        let mut hash = self.0;
        hash = (hash ^ (hash >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        hash = (hash ^ (hash >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        hash ^ (hash >> 31)
    }
}

pub type IdHash = std::hash::BuildHasherDefault<IdHasher>;

/// The registered catalog, its version and where each id sits in it (`find_def` reads through it).
struct Registered {
    defs: CardDefs,
    version: String,
    index: indexmap::IndexMap<String, usize, IdHash>,
    code_blocks: CodeBlocks,
}

/// R1183004 (Meditative+ #25 KY's Intuition): each card's code block, by catalog id, sorted by id —
/// the excerpt of its own script `crates/cards/build.rs` compiles in (`code_block_of`).
pub type CodeBlocks = &'static [(&'static str, &'static str)];

static REGISTERED: OnceLock<Registered> = OnceLock::new();

/// What `registered_catalog` answers before anything is registered.
static EMPTY: OnceLock<CardDefs> = OnceLock::new();

/// SURFACE §8: the testkit's thread-local catalog, when the calling thread's test set one.
#[cfg(feature = "testkit")]
fn test_override() -> Option<&'static CardDefs> {
    crate::testkit::scenario::catalog_override()
}

#[cfg(not(feature = "testkit"))]
fn test_override() -> Option<&'static CardDefs> {
    None
}

/// The catalog every reader searches: the shipped one a replay is folding under (R767000), else a
/// test's override, else the registered one, else none.
fn registered() -> &'static CardDefs {
    if let Some(shipped) = folding() {
        return &shipped.defs;
    }
    if let Some(defs) = test_override() {
        return defs;
    }
    match REGISTERED.get() {
        Some(registered) => &registered.defs,
        None => EMPTY.get_or_init(CardDefs::new),
    }
}

/// Registers the catalog with its code blocks (R1183004); no win-rate table is compiled in (R3049000).
/// Set once per process: a second call is ignored (SURFACE §3); a test that needs another catalog sets
/// the testkit's override instead (SURFACE §8).
pub fn register_catalog(defs: CardDefs, catalog_version: &str, code_blocks: CodeBlocks) {
    let index = defs.keys().enumerate().map(|(at, id)| (id.clone(), at)).collect();
    let _ = REGISTERED.set(Registered {
        defs,
        version: catalog_version.to_string(),
        index,
        code_blocks,
    });
}

/// R1183004: a card's code block — the testkit's override first, then the compiled table, never a
/// shipped catalog's (R1329000) — or `None` for a card with none (a token, a fused or crafted
/// definition, a fixture).
pub fn code_block_of(def_id: &str) -> Option<&'static str> {
    #[cfg(feature = "testkit")]
    if let Some(blocks) = crate::testkit::scenario::code_blocks_override() {
        return find_code_block(blocks, def_id);
    }
    find_code_block(REGISTERED.get()?.code_blocks, def_id)
}

fn find_code_block(blocks: CodeBlocks, def_id: &str) -> Option<&'static str> {
    blocks
        .binary_search_by(|(id, _)| (*id).cmp(def_id))
        .ok()
        .map(|at| blocks[at].1)
}

/// ME-STATS, R3049000: the win-rate table a state handed no snapshot reads (`win_rates::win_rates_of`):
/// the frozen table of the shipped catalog a replay folds under (R1266000), else the testkit's
/// override, else an empty one, since no table is compiled in.
pub fn registered_win_rates() -> &'static crate::win_rates::WinRateTable {
    if let Some(shipped) = folding() {
        return &shipped.win_rates;
    }
    #[cfg(feature = "testkit")]
    if let Some(table) = crate::testkit::scenario::win_rates_override() {
        return table;
    }
    EMPTY_WIN_RATES.get_or_init(crate::win_rates::WinRateTable::default)
}

static EMPTY_WIN_RATES: OnceLock<crate::win_rates::WinRateTable> = OnceLock::new();

pub fn registered_catalog() -> &'static CardDefs {
    registered()
}

/// Tokens and cards are also reachable by their §5 index ("43", "51.1", "T-rush") — within their set,
/// since an index is unique only there (B2.2: Core's "43" and Classic's "43" are two cards).
pub fn def_by_index(set: SetName, index: &str) -> Option<&'static CardDef> {
    registered()
        .values()
        .find(|def| def.set == set && def.index == index)
}

/// The id of the card at `index` in `set`, as a token summon names it (R103: none when the
/// registered catalog lacks it).
pub fn def_id_by_index(set: SetName, index: &str) -> Option<String> {
    def_by_index(set, index).map(|def| def.id.clone())
}

/// The registered catalog's version: "0" before one is registered, "test" while a test's override is
/// in force, and while a replay folds under a shipped catalog, that one's (R767000).
pub fn catalog_version() -> &'static str {
    if let Some(shipped) = folding() {
        return &shipped.version;
    }
    if test_override().is_some() {
        return "test";
    }
    match REGISTERED.get() {
        Some(registered) => &registered.version,
        None => "0",
    }
}

/// A definition by id: the state's transient ones first, then the catalog every reader searches, then,
/// under `testkit`, the stand-in card the id spells out (#3486). No `query`, pool or `registered()`
/// reader ever reaches a stand-in.
pub fn find_def<'a>(state: Option<&'a GameState>, def_id: &str) -> Option<&'a CardDef> {
    if let Some(def) = state.and_then(|state| state.transient_defs.get(def_id)) {
        return Some(def);
    }
    catalog_def(def_id).or_else(|| stand_in(def_id))
}

/// #3486: the testkit's stand-in card for an id that spells one out (`testkit/stand_in.rs`).
#[cfg(feature = "testkit")]
fn stand_in(def_id: &str) -> Option<&'static CardDef> {
    crate::testkit::stand_in::stand_in_def(def_id)
}

#[cfg(not(feature = "testkit"))]
fn stand_in(_def_id: &str) -> Option<&'static CardDef> {
    None
}

/// `find_def`'s catalog lookup: a past id's own definition (R3538002), the shipped catalog a
/// replay folds under, a test's override or the registered catalog.
fn catalog_def(def_id: &str) -> Option<&'static CardDef> {
    if split_past_id(def_id).is_some() {
        return past_def(def_id);
    }
    if let Some(shipped) = folding() {
        return shipped.find(def_id);
    }
    if let Some(defs) = test_override() {
        return defs.get(def_id);
    }
    let registered = REGISTERED.get()?;
    let at = *registered.index.get(def_id)?;
    registered.defs.get_index(at).map(|(_, def)| def)
}

// R767000: the shipped catalogs a replay folds under.

/// R767000: a shipped catalog version this build carries: its definitions, in order, where each id
/// sits in them, and the scripts kept for it (`<id>@<version>`, R388). A card with no script kept
/// runs the build's own.
pub struct ShippedCatalog {
    version: String,
    defs: CardDefs,
    index: IndexMap<String, usize, IdHash>,
    scripts: IndexMap<String, CardScripts, IdHash>,
    /// R1266000: the win-rate table this version shipped with, which its folds read.
    win_rates: crate::win_rates::WinRateTable,
    /// R2173000: the BUSTED and complicated lists this version shipped with, which its folds read;
    /// none for a version shipped before any card read them. R5558000: and its level lists.
    card_lists: Option<CardLists>,
}

/// R2173000: a shipped version's own BUSTED and complicated lists (R1846000), each sorted by id.
/// R5558000: and, where its file kept them, its Involved and Standard cards (the complexity levels
/// between, the Simple level being every card in none of the four) and its simple cards (R5239009).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CardLists {
    pub busted: Vec<&'static str>,
    pub complicated: Vec<&'static str>,
    /// R5558000: the Involved cards, over `STANDARD_LEVEL_CODE_LINES` and at most
    /// `COMPLICATED_CODE_LINES`; none for a version whose file kept none.
    pub involved: Option<Vec<&'static str>>,
    /// R5558000: the Standard cards, over `SIMPLE_LEVEL_CODE_LINES` and at most
    /// `STANDARD_LEVEL_CODE_LINES`; none for a version whose file kept none.
    pub standard: Option<Vec<&'static str>>,
    /// R5558000: the simple cards (`is_simple`, R5239009), at most `SIMPLE_CODE_LINES`; none for a
    /// version whose file kept none.
    pub simple: Option<Vec<&'static str>>,
}

impl CardLists {
    /// R2173000, R5558000: these lists, each sorted by id, so the engine finds an id by binary search.
    pub fn sorted(mut self) -> CardLists {
        self.busted.sort_unstable();
        self.complicated.sort_unstable();
        for list in [&mut self.involved, &mut self.standard, &mut self.simple]
            .into_iter()
            .flatten()
        {
            list.sort_unstable();
        }
        self
    }
}

impl ShippedCatalog {
    /// R767000: `version`'s catalog, indexed as `register_catalog` indexes the build's, with the empty
    /// win-rate table (R1266000; `with_win_rates` gives it another).
    pub fn new(version: &str, defs: CardDefs, scripts: IndexMap<String, CardScripts>) -> ShippedCatalog {
        let index = defs.keys().enumerate().map(|(at, id)| (id.clone(), at)).collect();
        ShippedCatalog {
            version: version.to_string(),
            defs,
            index,
            scripts: scripts.into_iter().collect(),
            win_rates: crate::win_rates::WinRateTable::default(),
            card_lists: None,
        }
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    /// Its definitions, in catalog order.
    pub fn defs(&self) -> &CardDefs {
        &self.defs
    }

    /// R1266000: this catalog with `table` as the win-rate table its version shipped with.
    pub fn with_win_rates(self, table: crate::win_rates::WinRateTable) -> ShippedCatalog {
        ShippedCatalog {
            win_rates: table,
            ..self
        }
    }

    pub fn win_rates(&self) -> &crate::win_rates::WinRateTable {
        &self.win_rates
    }

    /// R2173000: this catalog with `lists` as the BUSTED and complicated lists its version shipped
    /// with (R5558000: and its level lists), each sorted here so the engine finds an id by binary
    /// search.
    pub fn with_card_lists(self, lists: CardLists) -> ShippedCatalog {
        ShippedCatalog {
            card_lists: Some(lists.sorted()),
            ..self
        }
    }

    /// R2173000: the BUSTED and complicated lists its version shipped with, if it kept any.
    pub fn card_lists(&self) -> Option<&CardLists> {
        self.card_lists.as_ref()
    }

    fn find(&self, def_id: &str) -> Option<&CardDef> {
        let at = *self.index.get(def_id)?;
        self.defs.get_index(at).map(|(_, def)| def)
    }
}

impl std::fmt::Debug for ShippedCatalog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "ShippedCatalog({}: {} defs, {} kept scripts)",
            self.version,
            self.defs.len(),
            self.scripts.len()
        )
    }
}

/// R767000: where the build finds a shipped catalog by version, set once by
/// `jackioh_cards::register_all()`.
static SHIPPED: OnceLock<fn(&str) -> Option<&'static ShippedCatalog>> = OnceLock::new();

/// R767000: set where the shipped catalogs are found, once per process like `register_catalog`.
pub fn register_shipped(find: fn(&str) -> Option<&'static ShippedCatalog>) {
    let _ = SHIPPED.set(find);
}

// R3538002: a card's past versions (`<card>@<version>`).

/// R3538002: the mark a past version's id carries: `<card>@<version>`.
pub const PAST_ID_MARK: char = '@';

/// R3538000, R3538002: where the winrate of record and the past versions come from: the frozen
/// per-version tables and snapshots the cards crate compiles in. Set once by
/// `jackioh_cards::register_all()`, beside `register_shipped`.
#[derive(Clone, Copy)]
pub struct PastVersions {
    /// Past ids before `version`, oldest first.
    pub ids: fn(card: &str, version: &str) -> Vec<String>,
    /// A past id's definition, its `id` the past id.
    pub def: fn(past_id: &str) -> Option<&'static CardDef>,
    /// The script kept for a past id's game version, R767000's covering rule applied.
    pub kept: fn(past_id: &str) -> Option<&'static CardScripts>,
    /// The winrate row for `card` at or before `version`: `(wins, games)`.
    pub record: fn(card: &str, version: &str) -> Option<(i32, i32)>,
    /// R5558000: the card lists `version` kept (R2173000), sorted, without building its catalog; none
    /// for a version that kept none.
    pub lists: fn(version: &str) -> Option<&'static CardLists>,
}

static PAST_VERSIONS: OnceLock<PastVersions> = OnceLock::new();

/// R3538002: hands the past-versions provider to the engine (`jackioh_cards::register_all`). Set
/// once per process, as `register_catalog` is: a second call is ignored.
pub fn register_past_versions(versions: PastVersions) {
    let _ = PAST_VERSIONS.set(versions);
}

/// R3538002: split a past id (`<card>@<version>`) into its card and version. `None` for any other
/// id: a fused id, a crafted id, or a plain catalog id.
pub fn split_past_id(def_id: &str) -> Option<(&str, &str)> {
    if fused_head_len(def_id).is_some() || def_id.starts_with(CRAFT_ID_PREFIX) {
        return None;
    }
    def_id.split_once(PAST_ID_MARK)
}

/// R3538002: the card a (possibly past) id belongs to: the part before `@`, or the id itself.
pub fn past_card_of(def_id: &str) -> &str {
    match split_past_id(def_id) {
        Some((card, _)) => card,
        None => def_id,
    }
}

/// R3538002: the past ids of the card `def_id` names, oldest first. A past `def_id` lists only the
/// versions before its own. Reads the testkit's override first, then the provider.
pub fn past_ids_of(def_id: &str) -> Vec<String> {
    let (card, version) = match split_past_id(def_id) {
        Some((card, version)) => (card, version),
        None => (def_id, catalog_version()),
    };
    #[cfg(feature = "testkit")]
    if let Some(defs) = crate::testkit::scenario::past_defs_override() {
        let mut ids: Vec<String> = Vec::new();
        for def in defs {
            if past_card_of(&def.id) != card {
                continue;
            }
            if def.id == def_id {
                break;
            }
            ids.push(def.id.clone());
        }
        return ids;
    }
    match PAST_VERSIONS.get() {
        Some(versions) => (versions.ids)(card, version),
        None => Vec::new(),
    }
}

/// R3538002: a past id's definition: the testkit's override first, then the provider.
pub fn past_def(def_id: &str) -> Option<&'static CardDef> {
    #[cfg(feature = "testkit")]
    if let Some(defs) = crate::testkit::scenario::past_defs_override() {
        return defs.iter().find(|def| def.id == def_id);
    }
    PAST_VERSIONS.get().and_then(|versions| (versions.def)(def_id))
}

/// R3538002: the script kept for a past id's game version. None under the testkit's override, whose
/// defs run the override registry's scripts like any fixture card.
pub(crate) fn past_scripts(def_id: &str) -> Option<&'static CardScripts> {
    #[cfg(feature = "testkit")]
    if crate::testkit::scenario::past_defs_override().is_some() {
        return None;
    }
    PAST_VERSIONS.get().and_then(|versions| (versions.kept)(def_id))
}

/// R3538000: the winrate row the record reads for `card` at or before `version`: none before a
/// provider is registered.
pub(crate) fn past_record(card: &str, version: &str) -> Option<(i32, i32)> {
    PAST_VERSIONS
        .get()
        .and_then(|versions| (versions.record)(card, version))
}

/// R5558000: the card lists `version` kept, which a past id of it reads its level off: a test's
/// shipped catalog's while one is set (as `shipped_catalog` reads), else the provider's, which never
/// builds the version's catalog.
fn kept_lists(version: &str) -> Option<&'static CardLists> {
    if let Some(catalogs) = shipped_override() {
        return catalogs
            .iter()
            .find(|catalog| catalog.version == version)
            .and_then(ShippedCatalog::card_lists);
    }
    PAST_VERSIONS.get().and_then(|versions| (versions.lists)(version))
}

/// R767000: the testkit's thread-local shipped catalogs, when the calling thread's test set some.
#[cfg(feature = "testkit")]
fn shipped_override() -> Option<&'static [ShippedCatalog]> {
    crate::testkit::scenario::shipped_override()
}

#[cfg(not(feature = "testkit"))]
fn shipped_override() -> Option<&'static [ShippedCatalog]> {
    None
}

/// R767000: the shipped catalog of `version`, when this build carries it: a test's, while one is set
/// (it then stands for every version), else the build's.
pub fn shipped_catalog(version: &str) -> Option<&'static ShippedCatalog> {
    if let Some(catalogs) = shipped_override() {
        return catalogs.iter().find(|catalog| catalog.version == version);
    }
    SHIPPED.get().and_then(|find| find(version))
}

// CLAUDE.md rule 4's scoped exception (R767000): the shipped catalog this thread's fold runs under,
// set by `with_shipped` for that one call and put back after it, so nothing outlives the call.
thread_local! {
    static FOLDING: Cell<Option<&'static ShippedCatalog>> = const { Cell::new(None) };
}

/// R767000: the shipped catalog this thread is folding under, if any.
pub(crate) fn folding() -> Option<&'static ShippedCatalog> {
    FOLDING.with(Cell::get)
}

/// R767000: the script kept for `def_id` in the shipped catalog this thread is folding under.
pub(crate) fn folding_script(def_id: &str) -> Option<&'static CardScripts> {
    folding()?.scripts.get(def_id)
}

/// R767000: `run` under `shipped` (`None`: the build's own catalog), on this thread, for that call
/// alone. The catalog it ran under before is put back after it, a panic included.
pub fn with_shipped<T>(shipped: Option<&'static ShippedCatalog>, run: impl FnOnce() -> T) -> T {
    struct Restore(Option<&'static ShippedCatalog>);
    impl Drop for Restore {
        fn drop(&mut self) {
            FOLDING.with(|cell| cell.set(self.0));
        }
    }
    let _restore = Restore(FOLDING.with(|cell| cell.replace(shipped)));
    run()
}

// CLAUDE.md rule 4's scoped exception (R2201001): whether this thread's step in flight holds its
// game's pools, set by `with_pool_hold` for that one call, so every pool `query` builds reads it.
thread_local! {
    static POOL_HOLD: Cell<bool> = const { Cell::new(false) };
}

/// R2201001: whether the step in flight on this thread holds Legendary and Mythic cards out of its
/// random pools.
pub fn pool_held() -> bool {
    POOL_HOLD.with(Cell::get)
}

/// R2201001: the rarities a held pool leaves out.
pub const HELD_RARITIES: [Rarity; 2] = [Rarity::Legendary, Rarity::Mythic];

/// R2201001: whether a held pool leaves `def` out.
pub fn held_out(def: &CardDef) -> bool {
    pool_held() && HELD_RARITIES.contains(&def.rarity)
}

/// R2201001: `run` with this thread's pools held as `state`'s handicaps say (`state::holds_pools`),
/// the previous hold put back after it (a panic included), so a held step nested in an unheld one (the
/// AI's search, the autopilot) reads its own game's hold. Every entry point that steps a game runs
/// under it (`reduce`, `reduce_unpiloted`, `begin_game`); `create_game` draws from no pool.
pub fn with_pool_hold<T>(state: &GameState, run: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            POOL_HOLD.with(|cell| cell.set(self.0));
        }
    }
    let _restore = Restore(POOL_HOLD.with(|cell| cell.replace(crate::state::holds_pools(state))));
    run()
}

/// Panics when a def is missing: a card instance always has a definition.
pub fn def_of<'a>(state: Option<&'a GameState>, def_id: &str) -> &'a CardDef {
    match find_def(state, def_id) {
        Some(def) => def,
        None => panic!("unknown defId \"{def_id}\": register the catalog first"),
    }
}

// §5.1's one query function, and the cost every filter reads (R65).

/// R65 outside play: "an embiggen card's printed cost is its base price and an X-cost card's is 0".
/// Every pool, filter and comparison that looks at a *definition* rather than at a played instance
/// goes through this, so #7's cost brackets, #30's highest/lowest, #94's odd costs and Recruit all
/// read one number. The in-play calculation is `mana::effective_cost`, which starts from the instance.
pub fn query_cost(def: &CardDef) -> i32 {
    match def.cost {
        CardCost::X => 0,
        CardCost::Fixed(cost) => cost,
        CardCost::Embiggen { base, .. } => base,
    }
}

/// §5.1's `catalog.query({type, cost, costRange, tags, notTags, rarity, set, excludeDefId})`, plus the
/// identity fields a card needs to name a pool by hand. Every field is a narrowing filter, and `{}` is
/// every non-token card of every set (R380). A card writes one as `json_as(json!({ … }))`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct CatalogQueryArgs {
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub type_: Option<OneOrMany<CardType>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_range: Option<CostRange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Tag>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_tags: Option<Vec<Tag>>,
    /// R1422: has at least one of these tags.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub any_tags: Option<Vec<Tag>>,
    /// R1444: only Luck-based cards (`is_luck_based`), Meditative #101 Gachaholic's pool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub luck_based: Option<bool>,
    /// R1178001: `true` asks for embiggen cards only, the cards with two prices (a printed
    /// `CardCost::Embiggen`, `is_embiggen_card`), `false` forbids them (Meditative+ #22, #23).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embiggen: Option<bool>,
    /// R1080: the printed base attack and health a pool asks for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats: Option<AttackHealth>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rarity: Option<OneOrMany<Rarity>>,
    /// A set, or several ("Classic or Classic+"). Absent is every set that ships (R380, R1420).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set: Option<OneOrMany<SetName>>,
    /// R387: never these definitions, by catalog id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclude_def_id: Option<OneOrMany<String>>,
    /// R382: tokens may come out of this pool beside the cards.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with_tokens: Option<bool>,
    /// A catalog id, or several, for a pool a script names card by card or builds from ids it holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub def_id: Option<OneOrMany<String>>,
    /// §5.1: `true` asks for tokens only, `false` forbids them (the default already does).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<bool>,
    /// R1221: `true` asks for cards with a Tribute play cost only, `false` forbids them. A script
    /// flag, not catalog data, so the pool keeps up with every new Tribute card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tribute: Option<bool>,
    /// R1846000: `true` asks for BUSTED cards only, those whose script has more code lines than
    /// `BUSTED_CODE_LINES` (`is_busted`), `false` forbids them. Read off the compiled card metrics,
    /// so the pool grows with the catalog. R5558000: `true` is `complexity: "Busted"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub busted: Option<bool>,
    /// R1846000: `true` asks for complicated cards only, more code lines than
    /// `COMPLICATED_CODE_LINES` (`is_complicated`), `false` forbids them. R5558000: `true` is
    /// `complexity: ["Complicated", "Busted"]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub complicated: Option<bool>,
    /// R5558000: only cards whose complexity level (`complexity_of`) is one of these. A card with no
    /// level (a fused or crafted one, or one the metrics do not list) never matches. `busted: true` is
    /// `"Busted"` and `complicated: true` is `["Complicated", "Busted"]`, read off the same lists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub complexity: Option<OneOrMany<Complexity>>,
    /// R1846001: `true` widens a pool that names no set from the sets that ship (R380, R1420) to every
    /// set, single-player ones too (`SINGLE_PLAYER_SETS`). A pool that names its set or its cards
    /// keeps to them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub every_set: Option<bool>,
    /// R1859005: `true` asks for the cards the catalog marks `dealsDamage` only (R1748001), `false`
    /// forbids them (Stinkyscape #136 Magic Module's "a random Spell that deals damage").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deals_damage: Option<bool>,
    /// R1878000: prints every one of these keywords on its base face, as `stats` reads the base face
    /// (R1080): Stinkyscape #124's "a random Starship Piece". A keyword a card gains in play (granted,
    /// lent by its Embiggened version or by an aura) is not printed, so no pool reads it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keywords: Option<Vec<KeywordKind>>,
    /// R3134001: only cards whose base face has a Start of turn effect (`start`), an End of turn effect
    /// (`end`) or either (`either`) (`has_turn_hook`): Meditative #9 Joint Filing's "a random card with a
    /// Start of turn or an End of turn effect". Read off the registered script, as `tribute` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_hook: Option<TurnHookFilter>,
    /// R3538001: only cards whose tier of record (`win_rates::tier_of_record`) is one of these. A
    /// card with no record has no tier and never matches.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<OneOrMany<CardTier>>,
    /// R3538002: `also` draws the catalog's cards and their past versions; `only` draws past
    /// versions alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub past: Option<PastPool>,
    /// R3558005: only cards whose English name holds this, case-insensitively (a Grape is a card
    /// whose name holds "Grape"). An ASCII match, as card names are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_contains: Option<String>,
    /// R3566007: `true` asks for cards whose base face casts on draw (`StaticFlags.cast_on_draw`), `false`
    /// forbids them; read off the registered script, as `tribute` is (Stinkyscape+ #70 Spaceberry).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cast_on_draw: Option<bool>,
    /// R3869003: only cards whose base face's first declared target declares this aim outright
    /// (`TargetDecl.aim`): Stinkyscape #143 Book Launcher's harmful and helpful Books. A target that
    /// leaves its aim unset, which a random cast reads as harm (R656), matches neither, and neither does
    /// a card that declares no target; read off the registered script, as `tribute` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aim: Option<TargetAim>,
    /// R5239002 (FvH #100): only cards whose base face has at least one of these hooks (`has_hook`), read
    /// off the registered script as `turn_hook` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hooks: Option<Vec<HookFilter>>,
    /// R5239002: the card must also match at least one of these queries, each narrowing by its own
    /// fields alone: the set, token and held rules stay this query's (`sub_query_matches`). An empty
    /// list matches nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub any_of: Option<Vec<CatalogQueryArgs>>,
}

/// R5239002: which hook `CatalogQueryArgs.hooks` asks a card's base face for.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum HookFilter {
    /// A Death (`death`).
    Death,
    /// An Aura: a board aura, a hand aura or a cost aura (`aura`, `hand_aura`, `cost_aura`).
    Aura,
    /// A Cry (`cry`), a Spell's resolution included, since it runs from the same hook.
    Cry,
}

/// R5239002: whether this definition's base face has the hook `which` names, read off the registered
/// script without state like `has_turn_hook`. A card with no registered script has none.
fn has_hook(def: &CardDef, which: HookFilter) -> bool {
    crate::scripts::registered_entry(&def.id).is_some_and(|entry| match which {
        HookFilter::Death => entry.base.death.is_some(),
        HookFilter::Aura => {
            entry.base.aura.is_some() || entry.base.hand_aura.is_some() || entry.base.cost_aura.is_some()
        }
        HookFilter::Cry => entry.base.cry.is_some(),
    })
}

/// R5239002: whether a definition the outer query already let through matches one `anyOf` entry. The
/// entry narrows by the fields it names: one naming no set takes the definition's own (the outer query
/// chose the sets), and tokens the outer query let in stay in.
fn sub_query_matches(def: &CardDef, sub: &CatalogQueryArgs) -> bool {
    if sub.set.is_some() {
        return matches_query(def, sub, true);
    }
    let narrowed = CatalogQueryArgs {
        set: Some(OneOrMany::One(def.set)),
        ..sub.clone()
    };
    matches_query(def, &narrowed, true)
}

string_union! {
    /// R3538002: which past versions a pool draws beside the catalog's own cards.
    pub enum PastPool {
        Also = "also",
        Only = "only",
    }
}

string_union! {
    /// R5558000: a card's complexity level, read off its script's code lines as R1846000 counts them
    /// (`complexity_of`), ordered from simplest: Simple to `SIMPLE_LEVEL_CODE_LINES`, Standard to
    /// `STANDARD_LEVEL_CODE_LINES`, Involved to `COMPLICATED_CODE_LINES`, Complicated to
    /// `BUSTED_CODE_LINES`, and Busted over it; a card on a bound is on the lower level. A level, not a
    /// tier: `CardTier` is the win-rate tier (R3538001).
    pub enum Complexity {
        Simple = "Simple",
        Standard = "Standard",
        Involved = "Involved",
        Complicated = "Complicated",
        Busted = "Busted",
    }
}

/// R3134001: which turn hook `CatalogQueryArgs.turn_hook` asks a card for.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum TurnHookFilter {
    /// A Start of turn effect.
    Start,
    /// An End of turn effect.
    End,
    /// A Start of turn effect or an End of turn effect, or both.
    Either,
}

/// R3134001: whether this definition's base face has the turn hook `which` names — its script's
/// `start_of_turn` or `end_of_turn`, read off the registered script without state like
/// `has_tribute_cost`. A card with no registered script has neither.
fn has_turn_hook(def: &CardDef, which: TurnHookFilter) -> bool {
    crate::scripts::registered_entry(&def.id).is_some_and(|entry| {
        let start = entry.base.start_of_turn.is_some();
        let end = entry.base.end_of_turn.is_some();
        match which {
            TurnHookFilter::Start => start,
            TurnHookFilter::End => end,
            TurnHookFilter::Either => start || end,
        }
    })
}

/// R1221: whether this definition carries a Tribute play cost — the `tribute` static flag of its
/// base face, read off the registered script without state.
fn has_tribute_cost(def: &CardDef) -> bool {
    crate::scripts::registered_entry(&def.id)
        .map(|entry| {
            entry
                .base
                .static_flags
                .as_ref()
                .is_some_and(|flags| flags.tribute.unwrap_or(0) > 0)
        })
        .unwrap_or(false)
}

/// R3869003: the aim this definition's base face declares outright on its first target
/// (`TargetDecl.aim`), read off the registered script without state like `has_tribute_cost`; `None`
/// with no declared target or an aim left unset.
fn declared_aim(def: &CardDef) -> Option<TargetAim> {
    crate::scripts::registered_entry(&def.id)
        .and_then(|entry| entry.base.targets.first().and_then(|target| target.aim))
}

/// R3566007: whether this definition's base face casts on draw — the `cast_on_draw` static flag of
/// its registered script, read without state like `has_tribute_cost`.
fn has_cast_on_draw(def: &CardDef) -> bool {
    crate::scripts::registered_entry(&def.id).is_some_and(|entry| {
        entry
            .base
            .static_flags
            .as_ref()
            .is_some_and(|flags| flags.cast_on_draw == Some(true))
    })
}

fn as_list<T: PartialEq>(value: &Option<OneOrMany<T>>) -> &[T] {
    match value {
        Some(value) => value.as_slice(),
        None => &[],
    }
}

/// §5.1: "Random pools never include Token-tagged cards … unless the card names the pool itself".
/// A query names the token pool by asking for the Token tag or rarity, by setting `token: true`, or
/// by naming its members outright through `defId`. `withTokens` (R382) lets tokens in beside cards.
fn asks_for_tokens(args: &CatalogQueryArgs) -> bool {
    if let Some(token) = args.token {
        return token;
    }
    if args.with_tokens == Some(true) {
        return true;
    }
    if args.tags.as_ref().is_some_and(|tags| tags.contains(&Tag::Token)) {
        return true;
    }
    if as_list(&args.rarity).contains(&Rarity::Token) {
        return true;
    }
    !as_list(&args.def_id).is_empty()
}

/// R382: a Fruit pool holds the five Grapes (`GRAPE_ODDS`), the Tokens the designer made "to be
/// generated by any Fruit card", and no other Fruit token: Stinkyscape+ #6.1 Fine Fermented Grape and
/// the AI generated T-AI-1 and T-AI-2 carry the tag and stay out. A Prime pool and an AI pool, named by
/// one of `POOL_TOKEN_TAGS`, hold that tag's tokens, since their cards are all tokens (R1421). No other
/// pool reaches them.
fn tag_pool_takes_token(args: &CatalogQueryArgs, def: &CardDef) -> bool {
    let asked = args
        .tags
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .chain(args.any_tags.as_deref().unwrap_or(&[]));
    asked.into_iter().any(|tag| {
        def.tags.contains(tag)
            && (POOL_TOKEN_TAGS.contains(tag) || (*tag == Tag::Fruit && is_grape_def_id(&def.id)))
    })
}

/// R1444: the words of a card's text that make it flip a coin, read lower-cased.
pub const COIN_FLIP_WORDS: &str = "flip a coin";

/// MD-G1, R1444: a Luck-based card has a roll Lucky improves — it prints Lucky on either face (§6.1),
/// or its text flips a coin, whose better side is heads (R1440). Read off the definition, so Lucky
/// given to a card (R1438) never puts it in the pool.
pub fn is_luck_based(def: &CardDef) -> bool {
    [&def.base, &def.radiant].into_iter().any(|face| {
        has_keyword(&face.keywords, KeywordKind::Lucky) || face.text.to_lowercase().contains(COIN_FLIP_WORDS)
    })
}

/// R1178001: whether a definition is an embiggen card, one that prints two prices (`CardCost::Embiggen`:
/// its normal price and its Embiggened price, #1175's words). Read off the printed cost, never an
/// instance's, so a cost override, a discount or a Tune never makes a card one or unmakes it.
pub fn is_embiggen_card(def: &CardDef) -> bool {
    matches!(def.cost, CardCost::Embiggen { .. })
}

/// R674, R1857001: the cards only a rule makes, which no pool reaches unless it names them by id
/// (`defId`) and no deck holds: Glitch, which only R673's roll makes, and the Dormant Starship, which
/// only a Starship Piece's death summons (R1852000).
pub const RULE_MADE_DEF_IDS: [&str; 2] = [GLITCH_DEF_ID, DORMANT_STARSHIP_DEF_ID];

/// R674, R1857001: whether a definition is one of `RULE_MADE_DEF_IDS`.
pub fn made_by_a_rule(def: &CardDef) -> bool {
    RULE_MADE_DEF_IDS.contains(&def.id.as_str())
}

fn matches_query(def: &CardDef, args: &CatalogQueryArgs, tokens_allowed: bool) -> bool {
    // R674: Glitch is in no pool, not even one that takes every token; only R673's roll makes one.
    // R1857001: nor is the Dormant Starship, a card and no token, which only a piece's death summons.
    if made_by_a_rule(def) && !as_list(&args.def_id).contains(&def.id) {
        return false;
    }
    // R2201001: a held game's pools leave out Legendary and Mythic cards. A query naming one card
    // (`defId`) is a lookup of that card, not a pool, and is not held.
    if held_out(def) && as_list(&args.def_id).len() != 1 {
        return false;
    }
    if !tokens_allowed && def.is_token() && !tag_pool_takes_token(args, def) {
        return false;
    }
    if let Some(token) = args.token
        && def.is_token() != token
    {
        return false;
    }

    let types = as_list(&args.type_);
    if !types.is_empty() && !types.contains(&def.type_) {
        return false;
    }
    let rarities = as_list(&args.rarity);
    if !rarities.is_empty() && !rarities.contains(&def.rarity) {
        return false;
    }
    let sets = as_list(&args.set);
    if sets.is_empty() {
        // R1420: a pool that names no set draws from the sets that ship, unless it names its cards
        // outright (`defId`); one that names a set draws from that set, shipped or not. R1846001:
        // `everySet` adds the single-player sets.
        if as_list(&args.def_id).is_empty() && !set_is_open(def.set) && !every_set_takes(args, def.set) {
            return false;
        }
    } else if !sets.contains(&def.set) {
        return false;
    }

    // R3538002: a `defId` entry that is a card id names that card and its past ids; one that is a
    // past id names only itself.
    let def_ids = as_list(&args.def_id);
    if !def_ids.is_empty()
        && !def_ids.iter().any(|entry| {
            entry == &def.id || (split_past_id(entry).is_none() && past_card_of(&def.id) == entry)
        })
    {
        return false;
    }
    // R387, §5.1: a random pool never offers the card that generated it, named by its id. A card id
    // keeps its past ids out too (R3538002), so xxFreshJack's pool holds none of its own versions.
    if as_list(&args.exclude_def_id)
        .iter()
        .any(|entry| entry == &def.id || (split_past_id(entry).is_none() && past_card_of(&def.id) == entry))
    {
        return false;
    }
    // R3538001: the tier of record must be one of the tiers asked; a card with no record has no
    // tier and never matches.
    if !as_list(&args.tier).is_empty() {
        let Some(tier) = crate::win_rates::tier_of_record(&def.id) else {
            return false;
        };
        if !as_list(&args.tier).contains(&tier) {
            return false;
        }
    }

    if let Some(tags) = &args.tags
        && !tags.iter().all(|tag| def.tags.contains(tag))
    {
        return false;
    }
    if let Some(not_tags) = &args.not_tags
        && not_tags.iter().any(|tag| def.tags.contains(tag))
    {
        return false;
    }
    if let Some(any_tags) = &args.any_tags
        && !any_tags.iter().any(|tag| def.tags.contains(tag))
    {
        return false;
    }
    if args.luck_based == Some(true) && !is_luck_based(def) {
        return false;
    }
    if let Some(wanted) = args.embiggen
        && is_embiggen_card(def) != wanted
    {
        return false;
    }
    if let Some(wanted) = args.tribute
        && has_tribute_cost(def) != wanted
    {
        return false;
    }
    if let Some(wanted) = args.cast_on_draw
        && has_cast_on_draw(def) != wanted
    {
        return false;
    }
    // R5558000: `busted` is `complexity: "Busted"` and `complicated` is `["Complicated", "Busted"]`,
    // `false` forbidding the same levels, both read off `complexity_of` as the filter below is.
    if let Some(wanted) = args.busted
        && is_busted(&def.id) != wanted
    {
        return false;
    }
    if let Some(wanted) = args.complicated
        && is_complicated(&def.id) != wanted
    {
        return false;
    }
    // R5558000: the level must be one of the levels asked; a card with no level never matches.
    if !as_list(&args.complexity).is_empty() {
        let Some(level) = complexity_of(&def.id) else {
            return false;
        };
        if !as_list(&args.complexity).contains(&level) {
            return false;
        }
    }
    if let Some(wanted) = args.deals_damage
        && (def.deals_damage == Some(true)) != wanted
    {
        return false;
    }
    // R3869003: `aim` reads the registered base face's first declared target.
    if let Some(wanted) = args.aim
        && declared_aim(def) != Some(wanted)
    {
        return false;
    }
    // R3134001: `turnHook` reads the registered base-face script.
    if let Some(which) = args.turn_hook
        && !has_turn_hook(def, which)
    {
        return false;
    }
    // R5239002: `hooks` reads the registered base-face script too, any one of them enough.
    if let Some(hooks) = &args.hooks
        && !hooks.iter().any(|which| has_hook(def, *which))
    {
        return false;
    }
    // R5239002: `anyOf` holds when one of its queries matches.
    if let Some(any_of) = &args.any_of
        && !any_of.iter().any(|sub| sub_query_matches(def, sub))
    {
        return false;
    }
    // R1878000: `keywords` reads the printed base face too.
    if let Some(kinds) = &args.keywords
        && !kinds.iter().all(|kind| has_keyword(&def.base.keywords, *kind))
    {
        return false;
    }
    // R3558005: `nameContains` reads the English name, case-insensitively.
    if let Some(part) = &args.name_contains
        && !def.name.to_ascii_lowercase().contains(&part.to_ascii_lowercase())
    {
        return false;
    }
    // R1080: `stats` reads the printed base face; a face that prints none never matches.
    if let Some(wanted) = args.stats
        && (def.base.attack != Some(wanted.attack) || def.base.health != Some(wanted.health))
    {
        return false;
    }

    // R65: costs are read out of play, so X counts as 0 and an embiggen card as its base price.
    let cost = query_cost(def);
    if let Some(wanted) = args.cost
        && cost != wanted
    {
        return false;
    }
    if let Some(min) = args.cost_range.and_then(|range| range.min)
        && cost < min
    {
        return false;
    }
    if let Some(max) = args.cost_range.and_then(|range| range.max)
        && cost > max
    {
        return false;
    }
    true
}

/// R77, R102: the catalog ids a definition stands for when it generates — its own id, or, for a fused
/// definition (R179's `t-<n>:<a>+<b>`), every ingredient's, its fused ingredients' included, so a
/// fused card never generates any card it was made from (B4.1 rule 2). A crafted definition with no
/// ingredients stands for itself, which no pool can reach anyway.
pub fn self_def_ids(state: Option<&GameState>, def_id: &str) -> Vec<String> {
    match fused_id_parts(state, def_id) {
        None => vec![def_id.to_string()],
        Some(ingredients) => ingredients
            .iter()
            .flat_map(|id| self_def_ids(state, id))
            .collect(),
    }
}

/// R179: the ingredient ids a fused id (`t-<n>:<a>+<b>`, a fused ingredient in parentheses) names,
/// split at the top-level `+` signs; `None` for any other id. `fuse::fused_ingredients` is its reader
/// with R77's two-ingredient minimum. R469's Radiant mark (`<a>*`) is dropped here, since what a
/// card stands for is the definition, whichever face went in.
pub fn fused_id_parts(state: Option<&GameState>, def_id: &str) -> Option<Vec<String>> {
    fused_id_specs(state, def_id).map(|specs| specs.into_iter().map(|spec| spec.def_id).collect())
}

/// R468: what follows `t-<n>:` in a digest id, which names its ingredients by a hash of them alone.
pub const FUSED_DIGEST_MARK: &str = "#";

/// R469: the mark an ingredient that went in on its Radiant face carries in a readable fused id.
pub const RADIANT_INGREDIENT_MARK: &str = "*";

/// `/^t-\d+:/`: the length of a fused id's head, or `None` for an id no Fuse minted.
pub fn fused_head_len(def_id: &str) -> Option<usize> {
    let rest = def_id.strip_prefix("t-")?;
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 || rest.as_bytes().get(digits) != Some(&b':') {
        return None;
    }
    Some("t-".len() + digits + 1)
}

/// R468: whether a fused id is a digest of its ingredients rather than their names.
pub fn is_digest_id(def_id: &str) -> bool {
    match fused_head_len(def_id) {
        Some(head) => def_id[head..].starts_with(FUSED_DIGEST_MARK),
        None => false,
    }
}

pub(crate) fn copy_spec(entry: &FusedIngredient) -> FusedIngredient {
    FusedIngredient {
        def_id: entry.def_id.clone(),
        radiant: if entry.radiant == Some(true) {
            Some(true)
        } else {
            None
        },
    }
}

/// R179, R468, R469: the ingredients a fused id names, in order, each with its Radiant mark; `None`
/// for an id no Fuse minted, or a digest the state holds no definition of. A readable id is split at
/// its top-level `+` signs (a fused ingredient in parentheses, a Radiant one followed by `*`); a digest
/// id's list is its fused definition's `ingredients`.
pub fn fused_id_specs(state: Option<&GameState>, def_id: &str) -> Option<Vec<FusedIngredient>> {
    let head = fused_head_len(def_id)?;
    if is_digest_id(def_id) {
        let known = find_def(state, def_id)?.ingredients.as_ref()?;
        return Some(known.iter().map(copy_spec).collect());
    }
    let bytes = def_id.as_bytes();
    let mut specs: Vec<FusedIngredient> = Vec::new();
    let mut depth: i32 = 0;
    let mut start = head;
    for at in head..=bytes.len() {
        let ch = bytes.get(at).copied();
        if ch == Some(b'(') {
            depth += 1;
        } else if ch == Some(b')') {
            depth -= 1;
        } else if (ch == Some(b'+') && depth == 0) || at == bytes.len() {
            let mut part = &def_id[start..at];
            let radiant = part.ends_with(RADIANT_INGREDIENT_MARK);
            if radiant {
                part = &part[..part.len() - RADIANT_INGREDIENT_MARK.len()];
            }
            let name = if part.len() >= 2 && part.starts_with('(') && part.ends_with(')') {
                &part[1..part.len() - 1]
            } else {
                part
            };
            specs.push(FusedIngredient {
                def_id: name.to_string(),
                radiant: if radiant { Some(true) } else { None },
            });
            start = at + 1;
        }
    }
    if specs.iter().all(|spec| !spec.def_id.is_empty()) {
        Some(specs)
    } else {
        None
    }
}

/// §5.1, R387: "a random pool never includes the generating card's own definition". The running
/// card's ids (`self_def_ids`) are ADDED to whatever the caller already excludes, never put in its
/// place: a card whose text names its own exclusion keeps it when the card running that text is a
/// fused one (R77, R102).
pub fn excluding_def_id(
    state: Option<&GameState>,
    args: &CatalogQueryArgs,
    def_id: Option<&str>,
) -> CatalogQueryArgs {
    let Some(def_id) = def_id else {
        return args.clone();
    };
    let already: Vec<String> = as_list(&args.exclude_def_id).to_vec();
    let added: Vec<String> = self_def_ids(state, def_id)
        .into_iter()
        .filter(|id| !already.contains(id))
        .collect();
    if added.is_empty() {
        return args.clone();
    }
    let mut excluded = already;
    excluded.extend(added);
    CatalogQueryArgs {
        exclude_def_id: Some(OneOrMany::Many(excluded)),
        ..args.clone()
    }
}

/// §5's index as a number (SURFACE §4.4.4), so "2" sorts before "10" and a token index ("T-rush")
/// sorts last.
pub(crate) fn index_rank(index: &str) -> f64 {
    match index.parse::<f64>() {
        Ok(parsed) if parsed.is_finite() => parsed,
        _ => f64::INFINITY,
    }
}

/// B2.2: a set's place in the catalog order (`CATALOG_SETS`, which keeps a set's place when it
/// ships, R1420); a set the order does not name sorts last.
fn set_rank(set: SetName) -> usize {
    CATALOG_SETS
        .iter()
        .position(|listed| *listed == set)
        .unwrap_or(CATALOG_SETS.len())
}

#[cfg(feature = "testkit")]
fn previewed(set: SetName) -> bool {
    crate::testkit::preview::previewed(set)
}

#[cfg(not(feature = "testkit"))]
fn previewed(_set: SetName) -> bool {
    false
}

/// R1420: whether a pool that names no set may draw a card of `set`, and whether a deck may hold
/// one: a set that ships, or, under the testkit, a set this thread previews.
pub fn set_is_open(set: SetName) -> bool {
    set_ships(set) || previewed(set)
}

/// R1420, §2.6, §9.4 L3: whether a definition may be in a deck: a card, not a Token, of a set that is
/// open (`set_is_open`), and not one only a rule makes (`made_by_a_rule`: R1857001's Dormant
/// Starship). The validator, the deck builder and every random deck read this one test.
pub fn deckable(def: &CardDef) -> bool {
    !def.is_token() && !made_by_a_rule(def) && set_is_open(def.set)
}

/// R2204001, R2511001: the key a Discover from the catalog offers once. A definition that names the
/// Core card it copied (`CardDef.snapshot_of`) shares that card's key; every other card is its own.
/// The build's catalog names none, so an offer may show a Core card and its Legacy card both; the
/// catalogs shipped from v0.5.5 to v0.5.7 name one for each of Training Grounds #41–#60, so a replay
/// folded under one (R767000) offers what its game offered. Only the two Discovers read it
/// (`effects::choose`'s offer and `subsystems::scorer::top_three`); a deck holds both cards (R2511001).
pub fn pair_key(def: &CardDef) -> &str {
    def.snapshot_of.as_deref().unwrap_or(&def.id)
}

/// §5.1's single source of random pools and Discover: every definition the filters allow, in a strict
/// total order (set by `CATALOG_SETS`, §5 index as a number, the index, then the catalog id), so a
/// seeded `rng.pick`/`rng.shuffle` over it replays identically (R58, R60, §9.3). Only the registered
/// catalog is searched, so no pool can generate a fused or crafted definition. Under the testkit's
/// `pool-probe` each pool comes back rotated (`testkit/pool_probe.rs`, #3117).
pub fn query(args: &CatalogQueryArgs) -> Vec<&'static CardDef> {
    let tokens_allowed = asks_for_tokens(args);
    let mut pool: Vec<&'static CardDef> = if args.past == Some(PastPool::Only) {
        Vec::new()
    } else {
        registered()
            .values()
            .filter(|def| matches_query(def, args, tokens_allowed))
            .collect()
    };
    // R3538002: past versions join the pool when asked. With `defId` naming cards, only the cards
    // those entries belong to are expanded.
    if args.past.is_some() {
        let def_ids = as_list(&args.def_id);
        for def in registered().values() {
            if !def_ids.is_empty() && !def_ids.iter().any(|entry| past_card_of(entry) == def.id) {
                continue;
            }
            for past_id in past_ids_of(&def.id) {
                if let Some(past) = past_def(&past_id)
                    && matches_query(past, args, tokens_allowed)
                {
                    pool.push(past);
                }
            }
        }
    }
    pool.sort_by(|a, b| {
        let set_a = set_rank(a.set);
        let set_b = set_rank(b.set);
        if set_a != set_b {
            return set_a.cmp(&set_b);
        }
        // Compared, not subtracted: two token indexes are both +Infinity, and `Infinity - Infinity`
        // is NaN, which would skip both tie-breaks and break the total order (R58, R60, §9.3).
        let rank_a = index_rank(&a.index);
        let rank_b = index_rank(&b.index);
        if rank_a != rank_b {
            return if rank_a < rank_b {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        if a.index != b.index {
            return a.index.cmp(&b.index);
        }
        a.id.cmp(&b.id)
    });
    #[cfg(feature = "testkit")]
    crate::testkit::pool_probe::shift_pool(&mut pool);
    pool
}

// Grapes (C+ #65, #66; R382)

/// R960: one weighted roll over `table` — one draw of the match rng over the percents' sum,
/// walked in the table's order. `lucky` extra rolls (§6.1 Lucky X) keep the best, and the best is
/// the later entry, since the table runs from worst to best. Returns the rolled entry's def id.
pub fn roll_weighted(rng: &mut Rng, table: &[RollOdds], lucky: i32) -> String {
    // R2201001: a held game's table leaves out the entries a held pool would, and rolls the rest by
    // their own percents. A table left empty rolls nothing. An unheld game rolls the table as given.
    let kept: Vec<RollOdds>;
    let table = if pool_held() {
        kept = table
            .iter()
            .filter(|entry| !find_def(None, entry.def_id).is_some_and(held_out))
            .copied()
            .collect();
        if kept.is_empty() {
            return String::new();
        }
        &kept[..]
    } else {
        table
    };
    let roll = |rng: &mut Rng| -> usize {
        let total: i32 = table.iter().map(|entry| entry.percent).sum();
        let mut at = rng.int(total);
        for (i, entry) in table.iter().enumerate() {
            if at < entry.percent {
                return i;
            }
            at -= entry.percent;
        }
        table.len().saturating_sub(1)
    };
    // R5236020: a net luck below 0 rolls again too, keeping the worse entry.
    let index = if lucky == 0 {
        roll(rng)
    } else {
        rng.lucky(lucky, roll, |a, b| a.max(b))
    };
    let entry = table.get(index).or_else(|| table.last());
    entry.map(|entry| entry.def_id.to_string()).unwrap_or_default()
}

/// R382, BUILD §2: one Grape, `roll_weighted` on `GRAPE_ODDS`, which runs from worst to best (Rotten <
/// Normal < Large < Golden < Mythic). Returns the Grape's def id.
pub fn roll_grape(rng: &mut Rng, lucky: i32) -> String {
    roll_weighted(rng, GRAPE_ODDS, lucky)
}

/// The def ids `GRAPE_ODDS` rolls: a pool pick naming one of these is re-rolled (R382).
fn is_grape_def_id(def_id: &str) -> bool {
    GRAPE_ODDS.iter().any(|grape| grape.def_id == def_id)
}

/// R673: what the Glitch roll reads: the match's count of "… in the System" plays (`system_plays`).
pub type GlitchOdds = GameState;

// R3563000: random cards unique within one run (issue #3563).

/// R3563000: how many times one run has drawn each catalog id from its random pools.
pub type DrawTally = IndexMap<String, u32>;

/// R3563000: the testkit's unique-draws override on this thread, if any.
#[cfg(feature = "testkit")]
fn test_unique_draws() -> Option<bool> {
    crate::testkit::unique_draws::unique_draws_override()
}

/// R3563000: no override without the testkit, so no game changes there.
#[cfg(not(feature = "testkit"))]
fn test_unique_draws() -> Option<bool> {
    None
}

/// R3563000: whether random cards draw unique within one run: the testkit's override first, else
/// `UNIQUE_RANDOM_DRAWS`, on since the Stinkyscape+ release (#3573).
pub fn unique_draws() -> bool {
    test_unique_draws().unwrap_or(UNIQUE_RANDOM_DRAWS)
}

/// R3563000: how many times the run has drawn `def_id`: 0 when absent.
pub fn times_drawn(tally: &DrawTally, def_id: &str) -> u32 {
    tally.get(def_id).copied().unwrap_or(0)
}

/// R3563000: count one draw of `def_id`, while unique draws hold; nothing when they do not, so the
/// tally stays empty and filters nothing.
pub fn record_draw(tally: &mut DrawTally, def_id: &str) {
    if unique_draws() {
        *tally.entry(def_id.to_string()).or_default() += 1;
    }
}

/// R3563000: the pool's cards drawn fewest times this run, in pool order; an empty pool gives none.
pub fn least_drawn<'a>(pool: &[&'a CardDef], tally: &DrawTally) -> Vec<&'a CardDef> {
    let Some(fewest) = pool.iter().map(|def| times_drawn(tally, &def.id)).min() else {
        return Vec::new();
    };
    pool.iter()
        .filter(|def| times_drawn(tally, &def.id) == fewest)
        .copied()
        .collect()
}

/// R3563000: draw one card of the pool: with unique draws, evenly among the run's least-drawn (no
/// card twice until the whole pool has come once, then evenly from the whole pool again); without
/// them, today's draw, exactly `rng.pick`.
pub fn pick_unique<'a>(rng: &mut Rng, pool: &[&'a CardDef], tally: &mut DrawTally) -> Option<&'a CardDef> {
    if !unique_draws() {
        return rng.pick(pool).copied();
    }
    let fewest = least_drawn(pool, tally);
    let picked = rng.pick(&fewest).copied()?;
    record_draw(tally, &picked.id);
    Some(picked)
}

/// R382: draw the generated card from a pool with `rng.pick`, except that a Grape pick is rolled again
/// on `GRAPE_ODDS` (one extra draw, only then), so the Grape rarity pool persists across every kind of
/// Grape generation. A caller generating into a hand or a deck passes the state as `glitch`, so the pick
/// may become Glitch (R673).
pub fn pick_generated<'a>(
    rng: &mut Rng,
    pool: &[&'a CardDef],
    glitch: Option<&GlitchOdds>,
) -> Option<&'a CardDef> {
    pick_generated_unique(rng, pool, glitch, &mut DrawTally::new())
}

/// R3563000: `pick_generated` through the run's tally: the tally counts the pool's pick, which comes
/// before R382's Grape roll and R673's Glitch.
pub fn pick_generated_unique<'a>(
    rng: &mut Rng,
    pool: &[&'a CardDef],
    glitch: Option<&GlitchOdds>,
    tally: &mut DrawTally,
) -> Option<&'a CardDef> {
    let picked: Option<&'a CardDef> = pick_unique(rng, pool, tally);
    let def = match picked {
        Some(grape) if is_grape_def_id(&grape.id) => {
            let rolled = roll_grape(rng, 0);
            Some(find_def(None, &rolled).unwrap_or(grape))
        }
        other => other,
    };
    match (def, glitch) {
        (Some(def), Some(glitch)) => Some(glitch_or_not(rng, def, glitch)),
        (def, _) => def,
    }
}

/// R673: after a card is picked for a hand or a deck, n/10000 that it is Glitch instead, n the match's
/// System plays. One rng draw, and only when n is above 0, so a match with no System card draws as
/// before; a catalog without Glitch keeps the pick.
pub fn glitch_or_not<'a>(rng: &mut Rng, def: &'a CardDef, glitch: &GlitchOdds) -> &'a CardDef {
    let plays = glitch.system_plays.unwrap_or(0);
    if plays <= 0 {
        return def;
    }
    let roll = rng.int(GLITCH_ODDS_DENOMINATOR);
    if roll >= plays * GLITCH_ODDS_PER_SYSTEM_PLAY {
        return def;
    }
    find_def(None, GLITCH_DEF_ID).unwrap_or(def)
}

// R1846000: the card metrics, BUSTED and complicated cards (Stinkyscape #109, #111).

/// R1846000: the card metrics `crates/cards/build.rs` compiles in and `jackioh_cards::register_all`
/// hands over: each script's code lines (those above its tests that hold code once comments are out),
/// the two lists they make and the extra-turn cards (#3116), every catalog entry's, a token's included,
/// each sorted by id.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CardMetrics {
    /// Each catalog entry's script's code lines, by catalog id.
    pub code_lines: &'static [(&'static str, usize)],
    /// The BUSTED cards: more code lines than `BUSTED_CODE_LINES`.
    pub busted: &'static [&'static str],
    /// The complicated cards: more code lines than `COMPLICATED_CODE_LINES`.
    pub complicated: &'static [&'static str],
    /// #3116, R846: the cards whose script owes an extra turn
    /// (`jackioh_cards::code_lines::owes_extra_turn`), which the AI prices in hand.
    pub extra_turn_cards: &'static [&'static str],
}

/// R1846000: the compiled card metrics, set once by `register_card_metrics`, beside the registry.
static METRICS: OnceLock<CardMetrics> = OnceLock::new();

/// R1846000: hands the compiled card metrics to the engine (`jackioh_cards::register_all`). Set once
/// per process, as `register_catalog` is: a second call is ignored, and a test that needs other
/// metrics sets the testkit's override (`testkit::register_code_lines`) instead.
pub fn register_card_metrics(metrics: CardMetrics) {
    let _ = METRICS.set(metrics);
}

/// R1846000: the card metrics: the testkit's override first, then the compiled ones; none before
/// anything is registered. R2173000: while a replay folds under a shipped catalog that kept its own
/// lists, its BUSTED and complicated lists are that version's, beside the code lines and the extra-turn
/// cards above.
pub fn card_metrics() -> CardMetrics {
    let build = build_card_metrics();
    match folding().and_then(|shipped| shipped.card_lists.as_ref()) {
        Some(lists) => CardMetrics {
            code_lines: build.code_lines,
            busted: &lists.busted,
            complicated: &lists.complicated,
            extra_turn_cards: build.extra_turn_cards,
        },
        None => build,
    }
}

/// R1846000: the testkit's override of the compiled card metrics, else the compiled ones.
fn build_card_metrics() -> CardMetrics {
    #[cfg(feature = "testkit")]
    if let Some(metrics) = crate::testkit::scenario::card_metrics_override() {
        return metrics;
    }
    METRICS.get().copied().unwrap_or_default()
}

/// R1846000: a card's code lines, or `None` for a definition with no script of its own in the
/// catalog: a fused or crafted card, or a fixture the metrics do not list.
pub fn code_lines_of(def_id: &str) -> Option<usize> {
    let lines = card_metrics().code_lines;
    lines
        .binary_search_by(|(id, _)| (*id).cmp(def_id))
        .ok()
        .map(|at| lines[at].1)
}

/// R1846000: whether a definition is BUSTED, its script over `BUSTED_CODE_LINES` code lines.
/// R5558000: the Busted level (`complexity_of`).
pub fn is_busted(def_id: &str) -> bool {
    complexity_of(def_id) == Some(Complexity::Busted)
}

/// R1846000: whether a definition is complicated, its script over `COMPLICATED_CODE_LINES` code
/// lines. R5558000: the Complicated or the Busted level (`complexity_of`).
pub fn is_complicated(def_id: &str) -> bool {
    matches!(
        complexity_of(def_id),
        Some(Complexity::Complicated | Complexity::Busted)
    )
}

/// R5558000: the complexity level of a script of `lines` code lines: the first level whose upper
/// bound it is at most, so a script on a bound is on the lower level.
pub fn complexity_of_lines(lines: usize) -> Complexity {
    use crate::config::{
        BUSTED_CODE_LINES, COMPLICATED_CODE_LINES, SIMPLE_LEVEL_CODE_LINES, STANDARD_LEVEL_CODE_LINES,
    };
    if lines <= SIMPLE_LEVEL_CODE_LINES {
        Complexity::Simple
    } else if lines <= STANDARD_LEVEL_CODE_LINES {
        Complexity::Standard
    } else if lines <= COMPLICATED_CODE_LINES {
        Complexity::Involved
    } else if lines <= BUSTED_CODE_LINES {
        Complexity::Complicated
    } else {
        Complexity::Busted
    }
}

/// R5558000: the level `lists` give `def_id`: Busted or Complicated by those two lists, else, when
/// they kept the Involved and Standard lists, Involved, Standard or, in neither, Simple. Lists that
/// hold only the two (a version shipped before the levels) say only that a card in neither is at most
/// Involved: `fallback`, the level read elsewhere, capped there. A card in no list has a level only
/// when `fallback` has one: a fused or crafted id, which has no count, has none.
fn level_in(lists: &CardLists, def_id: &str, fallback: Option<Complexity>) -> Option<Complexity> {
    let holds = |list: &[&str]| list.binary_search(&def_id).is_ok();
    if holds(&lists.busted) {
        return Some(Complexity::Busted);
    }
    if holds(&lists.complicated) {
        return Some(Complexity::Complicated);
    }
    match (&lists.involved, &lists.standard) {
        (Some(involved), _) if holds(involved) => Some(Complexity::Involved),
        (_, Some(standard)) if holds(standard) => Some(Complexity::Standard),
        (Some(_), Some(_)) => fallback.map(|_| Complexity::Simple),
        _ => fallback.map(|level| level.min(Complexity::Involved)),
    }
}

/// R5558000: a definition's complexity level, by its script's code lines as R1846000 counts them.
/// `None` for a fused or crafted definition, or any the metrics do not list, as `code_lines_of` is.
/// While a replay folds under a version that kept its lists (R2173000), the level is the one those
/// lists give. A past id (`<card>@<version>`, R3538002) has the level its card had in that version's
/// kept lists, or, with none kept, its card's level now.
pub fn complexity_of(def_id: &str) -> Option<Complexity> {
    if let Some((card, version)) = split_past_id(def_id) {
        let current = complexity_of(card);
        return match kept_lists(version) {
            Some(lists) => level_in(lists, card, current),
            None => current,
        };
    }
    let built = code_lines_of(def_id).map(complexity_of_lines);
    match folding().and_then(ShippedCatalog::card_lists) {
        Some(lists) => level_in(lists, def_id, built),
        None => built,
    }
}

/// R5239009 (FvH #114 Kethspiracy): whether a definition is simple, its script at most
/// `SIMPLE_CODE_LINES` code lines as R1846000 counts them. A fused or crafted card, or one the metrics
/// do not list (`code_lines_of` is `None`), is not. R5558000: while a replay folds under a version that
/// kept its simple list, it is that list's.
pub fn is_simple(def_id: &str) -> bool {
    if let Some(simple) = folding()
        .and_then(ShippedCatalog::card_lists)
        .and_then(|lists| lists.simple.as_ref())
    {
        return simple.binary_search(&def_id).is_ok();
    }
    code_lines_of(def_id).is_some_and(|lines| lines <= crate::config::SIMPLE_CODE_LINES)
}

/// #3116, R846: whether a definition's script owes an extra turn (`CardMetrics::extra_turn_cards`), the
/// build's list whatever a replay folds under.
pub fn is_extra_turn_card(def_id: &str) -> bool {
    build_card_metrics()
        .extra_turn_cards
        .binary_search(&def_id)
        .is_ok()
}

/// R1846001: whether a query's `everySet` takes a card of `set` into a pool that names no set: a
/// single-player set (`SINGLE_PLAYER_SETS`). The sets that ship are in every such pool already.
fn every_set_takes(args: &CatalogQueryArgs, set: SetName) -> bool {
    args.every_set == Some(true) && crate::wire::SINGLE_PLAYER_SETS.contains(&set)
}

#[cfg(test)]
mod tests {
    use std::hash::{BuildHasher, Hash, Hasher};
    use std::sync::OnceLock;

    use indexmap::IndexMap;

    use super::{
        CRAFT_ID_PREFIX, CardLists, IdHash, IdHasher, PastVersions, ShippedCatalog, past_ids_of, past_record,
        past_scripts, register_past_versions, register_shipped, shipped_catalog, split_past_id,
    };
    use crate::script::CardScripts;
    use crate::win_rates::{WinRateRow, WinRateTable, win_rate_of_record};
    use crate::wire::{CardDef, CardDefs};

    /// The one card and the one shipped version the providers below answer for: names no other test
    /// in this binary uses, so every other lookup here reads as if nothing were registered.
    const CARD: &str = "provided-card";
    const SHIPPED_VERSION: &str = "provided-v1";

    fn provided_catalog() -> &'static ShippedCatalog {
        static CATALOG: OnceLock<ShippedCatalog> = OnceLock::new();
        CATALOG.get_or_init(|| {
            let face = serde_json::json!({ "text": "", "keywords": [] });
            let def: CardDef = serde_json::from_value(serde_json::json!({
                "id": CARD, "index": "1", "name": "Provided", "set": "Core", "type": "Spell",
                "rarity": "Common", "cost": 1, "tags": [], "token": false, "base": face, "radiant": face,
            }))
            .expect("a card definition");
            let defs: CardDefs = [(CARD.to_string(), def)].into_iter().collect();
            ShippedCatalog::new(SHIPPED_VERSION, defs, IndexMap::new())
                .with_win_rates(WinRateTable {
                    cards: vec![WinRateRow {
                        id: CARD.to_string(),
                        wins: 600,
                        games: 1000,
                    }],
                    ..WinRateTable::default()
                })
                .with_card_lists(CardLists {
                    busted: vec!["z-card", CARD],
                    complicated: vec![CARD],
                    ..CardLists::default()
                })
        })
    }

    fn kept() -> &'static CardScripts {
        static KEPT: OnceLock<CardScripts> = OnceLock::new();
        KEPT.get_or_init(CardScripts::default)
    }

    /// The cards crate's `register_all` hands the engine these two providers; here, fixtures.
    fn provide() {
        register_shipped(|version| (version == SHIPPED_VERSION).then(provided_catalog));
        register_past_versions(PastVersions {
            ids: |card, version| {
                if card == CARD && version == "v2" {
                    vec![format!("{CARD}@v1")]
                } else {
                    Vec::new()
                }
            },
            def: |_| None,
            kept: |past_id| (past_id == format!("{CARD}@v1")).then(kept),
            record: |card, _| (card == CARD).then_some((600, 1000)),
            lists: |_| None,
        });
    }

    /// R767000, R1266000, R2173000: a registered shipped catalog is found by its version, with the
    /// definitions, the win-rate table and the lists it was built with, the lists sorted (#3836: the
    /// registration and each accessor lived, reached only by the cards crate).
    #[test]
    fn r767000_a_registered_shipped_catalog_is_found_by_version_with_its_tables() {
        provide();
        let found = shipped_catalog(SHIPPED_VERSION).expect("the provider finds it");
        assert!(std::ptr::eq(found, provided_catalog()));
        assert!(shipped_catalog("provided-v0").is_none());
        assert_eq!(found.defs().keys().collect::<Vec<_>>(), vec![CARD]);
        assert_eq!(found.win_rates().cards.len(), 1);
        assert_eq!(found.win_rates().cards[0].wins, 600);
        assert_eq!(
            found.card_lists(),
            Some(&CardLists {
                busted: vec![CARD, "z-card"],
                complicated: vec![CARD],
                ..CardLists::default()
            })
        );
    }

    /// R3538002, R3538000: the past-versions provider answers a past id's earlier ids, the script kept
    /// for it and the card's record, which the record of a past id reads (#3836: each lived).
    #[test]
    fn r3538002_r3538000_the_past_versions_provider_answers_ids_kept_scripts_and_the_record() {
        provide();
        assert_eq!(past_ids_of(&format!("{CARD}@v2")), vec![format!("{CARD}@v1")]);
        assert!(past_scripts(&format!("{CARD}@v1")).is_some_and(|scripts| std::ptr::eq(scripts, kept())));
        assert_eq!(past_record(CARD, "v2"), Some((600, 1000)));
        assert_eq!(win_rate_of_record(&format!("{CARD}@v2")), Some((600, 1000)));
    }

    /// R3538002: a crafted id is no past id, whatever `@` it holds (#3836: `||` taken as `&&` split it).
    #[test]
    fn r3538002_a_crafted_id_is_no_past_id_whatever_it_holds() {
        assert_eq!(split_past_id(&format!("{CRAFT_ID_PREFIX}x@v1")), None);
        assert_eq!(split_past_id("card@v1"), Some(("card", "v1")));
    }

    fn hash_of<T: Hash>(value: T) -> u64 {
        IdHash::default().hash_one(value)
    }

    /// The registries' hasher keeps two thousand catalog-shaped ids apart, of every length a word's
    /// remainder can leave and of whole words, so a lookup by id stays one probe (#3836: a `mix`, a
    /// `write` or a remainder dropped, or folded in by `|` or `&`, lived).
    #[test]
    fn the_id_hasher_gives_each_catalog_id_a_hash_of_its_own() {
        let ids: Vec<String> = (0..1000)
            .map(|n| format!("classic-plus-{n}"))
            .chain((0..1000).map(|n| format!("s{n}")))
            .collect();
        let mut hashes: Vec<u64> = ids.iter().map(hash_of).collect();
        hashes.sort_unstable();
        hashes.dedup();
        assert_eq!(hashes.len(), ids.len());
    }

    /// `finish` brings every byte down to the low bits a table indexes by: a thousand ids fill about as
    /// many of 1024 buckets as a random hash would (632 on average; these fill 634).
    #[test]
    fn the_id_hasher_spreads_ids_over_a_tables_low_bits() {
        let mut buckets: Vec<u64> = (0..1000)
            .map(|n| hash_of(format!("classic-plus-{n:03}")) & 1023)
            .collect();
        buckets.sort_unstable();
        buckets.dedup();
        assert!(buckets.len() >= 550, "{} buckets", buckets.len());
    }

    /// Each of the hasher's writes folds its value in, and a remainder's length is part of it, so
    /// `ab` and `ab` with a zero byte after it differ.
    #[test]
    fn every_write_of_the_id_hasher_folds_its_value_in() {
        assert_ne!(hash_of(1u8), hash_of(2u8));
        assert_ne!(hash_of(1usize), hash_of(2usize));
        assert_ne!(hash_of(1u64), hash_of(2u64));
        let raw = |bytes: &[u8]| {
            let mut hasher = IdHasher::default();
            hasher.write(bytes);
            hasher.finish()
        };
        assert_ne!(raw(b"ab"), raw(b"ab\0"));
    }
}
