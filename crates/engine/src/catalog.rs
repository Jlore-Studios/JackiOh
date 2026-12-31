//! The card catalog: static client data (§9.4) in a `OnceLock` registry set once by `register_catalog`
//! (SURFACE §3, §6.6, §8), since a mutable static would leak cards across the tools' threads. A state's
//! `transient_defs` win over it, and a digest id's ingredients (R468) come from its fused definition.
//!
//! R767000: a replay folds under its shipped catalog (`with_shipped`, for one call on the calling thread),
//! which every reader here and `scripts::registered_entry` answer from first. R1329000: so do the compiled
//! tables, except code blocks (no final hash holds them) and code lines (no card reads a count). R2173000
//! (R1846003's obligation): the BUSTED and complicated lists (R1846000) are the shipped catalog's when it
//! kept them, else the build's, which no game on it could read.

use std::borrow::Cow;
use std::cell::Cell;
use std::cmp::Ordering;
use std::sync::OnceLock;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::config::{
    COSMIC_JADE_DEF_ID, CRAFT_ID_PREFIX, DORMANT_STARSHIP_DEF_ID, GLITCH_DEF_ID, GLITCH_ODDS_DENOMINATOR,
    GLITCH_ODDS_PER_SYSTEM_PLAY, GRAPE_ODDS, MAX_MANA, MINION_ODDS, POOL_TOKEN_TAGS, RollOdds,
    STARSHIP_LAUNCH_COST, UNIQUE_RANDOM_DRAWS, WARHERO_TAG_DEF_ID,
};
use crate::id_table::{IdTable, Place};
use crate::rng::Rng;
use crate::script::CardScripts;
use crate::state::GameState;
use crate::wire::{
    AttackHealth, CATALOG_SETS, CardCost, CardDef, CardDefs, CardTier, CardType, CostRange, Format,
    FusedIngredient, KeywordKind, OneOrMany, Rarity, SetName, Tag, TargetAim, has_keyword, set_ships,
    string_union,
};

/// A fast hasher for card ids: SipHash's defense against chosen keys buys nothing on the catalog's own keys,
/// and map order stays insertion order.
#[derive(Default, Clone, Copy)]
pub struct IdHasher(u64);

impl IdHasher {
    fn mix(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

impl std::hash::Hasher for IdHasher {
    fn write(&mut self, bytes: &[u8]) {
        let (words, rest) = bytes.as_chunks::<8>();
        for word in words {
            self.mix(u64::from_le_bytes(*word));
        }
        if !rest.is_empty() {
            let mut eight = [0u8; 8];
            eight[..rest.len()].copy_from_slice(rest);
            // The remainder's length, in the top byte it leaves empty.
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
    /// splitmix64's finaliser, so the indexed low bits depend on every byte.
    fn finish(&self) -> u64 {
        let mut hash = self.0;
        hash = (hash ^ (hash >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        hash = (hash ^ (hash >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        hash ^ (hash >> 31)
    }
}

pub type IdHash = std::hash::BuildHasherDefault<IdHasher>;

/// The registered catalog, its version and id index.
struct Registered {
    defs: CardDefs,
    version: String,
    index: indexmap::IndexMap<String, usize, IdHash>,
    /// `index`, read first (#9284).
    table: IdTable,
    code_blocks: CodeBlocks,
    lists: Lists,
}

/// What rules draw from again and again and the catalog alone decides, each worked out when first asked.
#[derive(Default)]
pub(crate) struct Lists {
    /// The catalog in `query`'s total order.
    ordered: OnceLock<Vec<&'static CardDef>>,
    /// `resources::resource_def_ids`.
    pub(crate) resources: OnceLock<Vec<String>>,
    /// `marketplace::credit_paying_def_ids`.
    pub(crate) paying: OnceLock<Vec<String>>,
    /// `marketplace::family_of` each pool the Marketplace rolls from.
    pub(crate) market: OnceLock<Vec<(crate::config::MarketPool, Vec<&'static CardDef>)>>,
}

/// R1183004 (Meditative+ #25): each card's code block by catalog id, sorted.
pub type CodeBlocks = &'static [(&'static str, &'static str)];

static REGISTERED: OnceLock<Registered> = OnceLock::new();

/// What `registered_catalog` answers unregistered.
static EMPTY: OnceLock<CardDefs> = OnceLock::new();

/// SURFACE §8: the testkit's thread-local catalog, if set.
#[cfg(feature = "testkit")]
fn test_override() -> Option<&'static CardDefs> {
    crate::testkit::scenario::catalog_override()
}

#[cfg(not(feature = "testkit"))]
fn test_override() -> Option<&'static CardDefs> {
    None
}

/// The searched catalog: a replay's shipped one (R767000), a test's override, or the registered one.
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

/// Registers the catalog and code blocks (R1183004; no win-rate table, R3049000), once (SURFACE §3); tests
/// use the testkit's override (SURFACE §8).
pub fn register_catalog(defs: CardDefs, catalog_version: &str, code_blocks: CodeBlocks) {
    let index = defs.keys().enumerate().map(|(at, id)| (id.clone(), at)).collect();
    let table = IdTable::new(defs.keys().map(String::as_str));
    let _ = REGISTERED.set(Registered {
        defs,
        table,
        version: catalog_version.to_string(),
        index,
        code_blocks,
        lists: Lists::default(),
    });
}

/// The build's own catalog's lists; `None` while a replay's catalog (R767000) or a test's is read instead.
pub(crate) fn own_lists() -> Option<&'static Lists> {
    if folding().is_some() || test_override().is_some() {
        return None;
    }
    REGISTERED.get().map(|registered| &registered.lists)
}

/// R1183004: a card's code block: the testkit's override, else the compiled table, never a shipped catalog's
/// (R1329000).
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

/// ME-STATS, R3049000: the win-rate table without a snapshot: a replay's frozen one (R1266000), the
/// testkit's, or empty.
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

/// A card by its §5 index within its set, where alone it is unique (B2.2).
pub fn def_by_index(set: SetName, index: &str) -> Option<&'static CardDef> {
    registered()
        .values()
        .find(|def| def.set == set && def.index == index)
}

/// The id at `index` in `set`, for a token summon (R103: none if missing).
pub fn def_id_by_index(set: SetName, index: &str) -> Option<String> {
    def_by_index(set, index).map(|def| def.id.clone())
}

/// The catalog's version: "0" unregistered, "test" under an override, a replay's while folding (R767000).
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

/// A definition by id: the state's transient ones, the catalog, then under `testkit` a stand-in (#3486) no
/// pool reader reaches.
pub fn find_def<'a>(state: Option<&'a GameState>, def_id: &str) -> Option<&'a CardDef> {
    if let Some(state) = state
        && let Some(def) = transient_def(state, def_id)
    {
        return Some(def);
    }
    catalog_def(def_id).or_else(|| stand_in(def_id))
}

/// Up to this many transient definitions are compared one by one, cheaper than hashing the id (#9284).
const TRANSIENT_SCAN: usize = 8;

fn transient_def<'a>(state: &'a GameState, def_id: &str) -> Option<&'a CardDef> {
    let defs = &state.transient_defs;
    if defs.len() > TRANSIENT_SCAN {
        return defs.get(def_id);
    }
    defs.iter().find(|(id, _)| *id == def_id).map(|(_, def)| def)
}

/// #3486: the testkit's stand-in for an id.
#[cfg(feature = "testkit")]
fn stand_in(def_id: &str) -> Option<&'static CardDef> {
    crate::testkit::stand_in::stand_in_def(def_id)
}

#[cfg(not(feature = "testkit"))]
fn stand_in(_def_id: &str) -> Option<&'static CardDef> {
    None
}

/// `find_def`'s catalog lookup: a past id's def (R3538002), else the searched catalog.
fn catalog_def(def_id: &str) -> Option<&'static CardDef> {
    // The build's own catalog first, where nearly every read ends (#9284).
    if folding().is_none()
        && test_override().is_none()
        && let Some(registered) = REGISTERED.get()
    {
        match registered.table.place_of(def_id) {
            Place::At(at) => return registered.defs.get_index(at).map(|(_, def)| def),
            Place::Nowhere => return None,
            Place::Unread => {}
        }
    }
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

/// R767000: a shipped catalog version: its definitions, index and kept scripts (`<id>@<version>`, R388).
pub struct ShippedCatalog {
    version: String,
    defs: Cow<'static, CardDefs>,
    index: IndexMap<String, usize, IdHash>,
    scripts: IndexMap<String, CardScripts, IdHash>,
    /// R1266000: this version's win-rate table.
    win_rates: crate::win_rates::WinRateTable,
    /// R2173000: this version's lists, if any; its folds read them. R5558000: its level lists too.
    card_lists: Option<CardLists>,
    /// R8973000: its games ran before a copy kept the numbers printed on its card.
    copies_drop_numbers: bool,
    /// R9280000: its games' max mana cap.
    mana_cap: i32,
    /// R9652000: its launch cost.
    launch_cost: i32,
    /// R9686003: its games remembered a played card's rank without its BOOST.
    remembers_unboosted: bool,
    /// R9659000: its games' "may attack again" gave back every attack of the turn.
    refreshes_every_attack: bool,
    /// R10232001: its games' Marketplace offered cards at any price.
    offers_any_price: bool,
    /// R10343017: its games' Marketplace rolled cards, not contracts.
    rolls_market_cards: bool,
    /// R10343000: the most a Nerf, a fusion or a craft could make a card cost in its games, if less than now.
    card_cost_cap: Option<i32>,
}

/// R2173000: a shipped version's BUSTED and complicated lists (R1846000), sorted. R5558000: and, where its
/// file kept them, its Involved, Standard and simple (R5239009) cards; Simple is every card in none of the
/// four.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CardLists {
    pub busted: Vec<&'static str>,
    pub complicated: Vec<&'static str>,
    /// R5558000: the Involved cards; none when the version's file kept none.
    pub involved: Option<Vec<&'static str>>,
    /// R5558000: the Standard cards; likewise.
    pub standard: Option<Vec<&'static str>>,
    /// R5558000: the simple cards (`is_simple`, R5239009); likewise.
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
    /// R767000: `version`'s catalog with an empty win-rate table (R1266000).
    pub fn new(version: &str, defs: CardDefs, scripts: IndexMap<String, CardScripts>) -> ShippedCatalog {
        ShippedCatalog::over(version, Cow::Owned(defs), scripts)
    }

    /// R767000: as `new`, over definitions already kept for the whole run, borrowed rather than copied.
    pub fn borrowing(
        version: &str,
        defs: &'static CardDefs,
        scripts: IndexMap<String, CardScripts>,
    ) -> ShippedCatalog {
        ShippedCatalog::over(version, Cow::Borrowed(defs), scripts)
    }

    fn over(
        version: &str,
        defs: Cow<'static, CardDefs>,
        scripts: IndexMap<String, CardScripts>,
    ) -> ShippedCatalog {
        let index = defs.keys().enumerate().map(|(at, id)| (id.clone(), at)).collect();
        ShippedCatalog {
            version: version.to_string(),
            defs,
            index,
            scripts: scripts.into_iter().collect(),
            win_rates: crate::win_rates::WinRateTable::default(),
            card_lists: None,
            copies_drop_numbers: false,
            mana_cap: MAX_MANA,
            launch_cost: STARSHIP_LAUNCH_COST,
            remembers_unboosted: false,
            refreshes_every_attack: false,
            offers_any_price: false,
            rolls_market_cards: false,
            card_cost_cap: None,
        }
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    /// Its definitions, in order.
    pub fn defs(&self) -> &CardDefs {
        &self.defs
    }

    /// R1266000: with `table` as its win-rate table.
    pub fn with_win_rates(self, table: crate::win_rates::WinRateTable) -> ShippedCatalog {
        ShippedCatalog {
            win_rates: table,
            ..self
        }
    }

    pub fn win_rates(&self) -> &crate::win_rates::WinRateTable {
        &self.win_rates
    }

    /// R2173000: with `lists` (R5558000: level lists too), sorted for binary search.
    pub fn with_card_lists(self, lists: CardLists) -> ShippedCatalog {
        ShippedCatalog {
            card_lists: Some(lists.sorted()),
            ..self
        }
    }

    /// R2173000: its version's lists, if kept.
    pub fn card_lists(&self) -> Option<&CardLists> {
        self.card_lists.as_ref()
    }

    /// R8973000, R767000: as a version whose copies dropped the numbers printed on a card.
    pub fn with_copies_dropping_numbers(self) -> ShippedCatalog {
        ShippedCatalog {
            copies_drop_numbers: true,
            ..self
        }
    }

    /// R9280000: as a version of cap `mana_cap`.
    pub fn with_mana_cap(self, mana_cap: i32) -> ShippedCatalog {
        ShippedCatalog { mana_cap, ..self }
    }

    /// R9652000: with its launch cost.
    pub fn with_launch_cost(self, launch_cost: i32) -> ShippedCatalog {
        ShippedCatalog { launch_cost, ..self }
    }

    /// R10343000, R767000: with its Nerfs, fusions and crafts stopping at `cap`.
    pub fn with_card_cost_cap(self, cap: i32) -> ShippedCatalog {
        ShippedCatalog {
            card_cost_cap: Some(cap),
            ..self
        }
    }

    /// R9686003, R767000.
    pub fn with_unboosted_memory(self) -> ShippedCatalog {
        ShippedCatalog {
            remembers_unboosted: true,
            ..self
        }
    }

    /// R9659000, R767000.
    pub fn with_every_attack_refreshed(self) -> ShippedCatalog {
        ShippedCatalog {
            refreshes_every_attack: true,
            ..self
        }
    }

    /// R10232001, R767000.
    pub fn with_offers_at_any_price(self) -> ShippedCatalog {
        ShippedCatalog {
            offers_any_price: true,
            ..self
        }
    }

    /// R10343017, R767000.
    pub fn with_rolled_market_cards(self) -> ShippedCatalog {
        ShippedCatalog {
            rolls_market_cards: true,
            ..self
        }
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

/// R767000: the shipped-catalog finder, set once by `jackioh_cards::register_all()`.
static SHIPPED: OnceLock<fn(&str) -> Option<&'static ShippedCatalog>> = OnceLock::new();

/// R767000: set the shipped-catalog finder, once.
pub fn register_shipped(find: fn(&str) -> Option<&'static ShippedCatalog>) {
    let _ = SHIPPED.set(find);
}

// R3538002: a card's past versions.

/// R3538002: the mark in a past id (`<card>@<version>`).
pub const PAST_ID_MARK: char = '@';

/// R3538000, R3538002: the compiled winrate of record and past versions, set once by
/// `jackioh_cards::register_all()`.
#[derive(Clone, Copy)]
pub struct PastVersions {
    /// Past ids before `version`, oldest first; `past` when asked for the past id `<card>@<version>`
    /// (R8459000).
    pub ids: fn(card: &str, version: &str, past: bool) -> Vec<String>,
    /// A past id's definition, its `id` the past id.
    pub def: fn(past_id: &str) -> Option<&'static CardDef>,
    /// The definitions of `ids` for a card (not a past id) at `version`, in that order, when they are worked
    /// out already, as the build's own version's are; `None` leaves it to `ids` and `def` (#9555).
    pub defs: fn(card: &str, version: &str) -> Option<&'static [&'static CardDef]>,
    /// The script kept for a past id (R767000's covering rule).
    pub kept: fn(past_id: &str) -> Option<&'static CardScripts>,
    /// The winrate row for `card` at or before `version`: `(wins, games)`.
    pub record: fn(card: &str, version: &str) -> Option<(i32, i32)>,
    /// R5558000, R2173000: `version`'s kept lists, sorted, without building its catalog.
    pub lists: fn(version: &str) -> Option<&'static CardLists>,
}

static PAST_VERSIONS: OnceLock<PastVersions> = OnceLock::new();

/// R3538002: register the past-versions provider, once.
pub fn register_past_versions(versions: PastVersions) {
    let _ = PAST_VERSIONS.set(versions);
}

/// R3538002: split a past id into card and version; `None` otherwise.
pub fn split_past_id(def_id: &str) -> Option<(&str, &str)> {
    // Every lookup asks this and nearly no id has the mark, so all its bytes are read at once, with no early
    // exit, which the compiler turns into a few vector steps.
    let marked = def_id
        .bytes()
        .fold(false, |marked, byte| marked | (byte == PAST_ID_MARK as u8));
    if !marked || fused_head_len(def_id).is_some() || def_id.starts_with(CRAFT_ID_PREFIX) {
        return None;
    }
    def_id.split_once(PAST_ID_MARK)
}

/// R3538002: the card an id belongs to: the part before `@`, or the id.
pub fn past_card_of(def_id: &str) -> &str {
    match split_past_id(def_id) {
        Some((card, _)) => card,
        None => def_id,
    }
}

/// R9534000: the version of its card a past id is, a fused one's the card it still is (R9157000); `None` for
/// a card that is up to date.
pub fn past_version_of(def_id: &str) -> Option<&str> {
    split_past_id(identity_of(def_id)).map(|(_, version)| version)
}

/// R9534000: a past version's name as the game prints it, its version after it: "Grog [v0.6.7b]".
pub fn versioned_name(name: &str, version: &str) -> String {
    format!("{name} [{version}]")
}

/// R3538002: the past ids of `def_id`'s card, oldest first (a past id lists earlier ones only).
pub fn past_ids_of(def_id: &str) -> Vec<String> {
    let (card, version, past) = match split_past_id(def_id) {
        Some((card, version)) => (card, version, true),
        None => (def_id, catalog_version(), false),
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
        Some(versions) => (versions.ids)(card, version, past),
        None => Vec::new(),
    }
}

/// R3538002: the definitions of `past_ids_of(card)`, in its order, for a card's own id.
fn past_defs_of(card: &str) -> Cow<'static, [&'static CardDef]> {
    #[cfg(feature = "testkit")]
    let overridden = crate::testkit::scenario::past_defs_override().is_some();
    #[cfg(not(feature = "testkit"))]
    let overridden = false;
    if !overridden
        && let Some(versions) = PAST_VERSIONS.get()
        && let Some(defs) = (versions.defs)(card, catalog_version())
    {
        return Cow::Borrowed(defs);
    }
    Cow::Owned(past_ids_of(card).iter().filter_map(|id| past_def(id)).collect())
}

/// R3538002: a past id's definition, the testkit's override first.
pub fn past_def(def_id: &str) -> Option<&'static CardDef> {
    #[cfg(feature = "testkit")]
    if let Some(defs) = crate::testkit::scenario::past_defs_override() {
        return defs.iter().find(|def| def.id == def_id);
    }
    PAST_VERSIONS.get().and_then(|versions| (versions.def)(def_id))
}

/// R3538002: the script kept for a past id; none under the testkit's override.
pub(crate) fn past_scripts(def_id: &str) -> Option<&'static CardScripts> {
    #[cfg(feature = "testkit")]
    if crate::testkit::scenario::past_defs_override().is_some() {
        return None;
    }
    PAST_VERSIONS.get().and_then(|versions| (versions.kept)(def_id))
}

/// R3538000: the winrate row for `card` at or before `version`, if a provider is registered.
pub(crate) fn past_record(card: &str, version: &str) -> Option<(i32, i32)> {
    PAST_VERSIONS
        .get()
        .and_then(|versions| (versions.record)(card, version))
}

/// R5558000: the card lists `version` kept, for a past id's level: a test's shipped catalog's while one is
/// set (as `shipped_catalog` reads), else the provider's, which never builds the version's catalog.
fn kept_lists(version: &str) -> Option<&'static CardLists> {
    if let Some(catalogs) = shipped_override() {
        return catalogs
            .iter()
            .find(|catalog| catalog.version == version)
            .and_then(ShippedCatalog::card_lists);
    }
    PAST_VERSIONS.get().and_then(|versions| (versions.lists)(version))
}

/// R767000: the testkit's thread-local shipped catalogs, if set.
#[cfg(feature = "testkit")]
fn shipped_override() -> Option<&'static [ShippedCatalog]> {
    crate::testkit::scenario::shipped_override()
}

#[cfg(not(feature = "testkit"))]
fn shipped_override() -> Option<&'static [ShippedCatalog]> {
    None
}

/// R767000: `version`'s shipped catalog: a test's while set, else the build's.
pub fn shipped_catalog(version: &str) -> Option<&'static ShippedCatalog> {
    if let Some(catalogs) = shipped_override() {
        return catalogs.iter().find(|catalog| catalog.version == version);
    }
    SHIPPED.get().and_then(|find| find(version))
}

// CLAUDE.md rule 4's scoped exception (R767000): this thread's fold catalog, set for one `with_shipped` call.
thread_local! {
    static FOLDING: Cell<Option<&'static ShippedCatalog>> = const { Cell::new(None) };
}

/// R767000: the catalog this thread folds under.
pub(crate) fn folding() -> Option<&'static ShippedCatalog> {
    FOLDING.with(Cell::get)
}

/// R767000: `def_id`'s kept script in that catalog.
pub(crate) fn folding_script(def_id: &str) -> Option<&'static CardScripts> {
    folding()?.scripts.get(def_id)
}

/// R8973000: whether a copy keeps the numbers printed on its card, as every game but an older version's fold
/// (R767000) has it.
pub(crate) fn copies_keep_numbers() -> bool {
    !folding().is_some_and(|shipped| shipped.copies_drop_numbers)
}

/// R9280000: §2.3's cap: `MAX_MANA`, or the folding version's (R767000).
pub fn standard_mana_cap() -> i32 {
    folding().map_or(MAX_MANA, |shipped| shipped.mana_cap)
}

/// R10343000: `cap` (`FUSE_COST_CAP`, `TUNE_COST_CAP` or `CRAFT_MAX_COST`), or the folding version's if lower
/// (R767000).
pub fn standard_cost_cap(cap: i32) -> i32 {
    folding()
        .and_then(|shipped| shipped.card_cost_cap)
        .map_or(cap, |earlier| earlier.min(cap))
}

/// R9652000: the launch's cost, or the folding version's (R767000).
pub fn standard_launch_cost() -> i32 {
    folding().map_or(STARSHIP_LAUNCH_COST, |shipped| shipped.launch_cost)
}

/// R9686003: whether a played card's rank is remembered with its BOOST; not in an older version's fold (R767000).
pub(crate) fn remembers_boosts() -> bool {
    !folding().is_some_and(|shipped| shipped.remembers_unboosted)
}

/// R9659000: whether "may attack again" gives back every attack of the turn, as in an older version's fold (R767000).
pub(crate) fn refreshes_every_attack() -> bool {
    folding().is_some_and(|shipped| shipped.refreshes_every_attack)
}

/// R10232001: whether the Marketplace offers cards at any price, as in an older version's fold (R767000).
pub(crate) fn offers_any_price() -> bool {
    folding().is_some_and(|shipped| shipped.offers_any_price)
}

/// R10343017: whether the Marketplace rolls cards, not contracts, as in an older version's fold (R767000).
pub(crate) fn rolls_market_cards() -> bool {
    folding().is_some_and(|shipped| shipped.rolls_market_cards)
}

/// R767000: `run` under `shipped` (`None`: the build's) on this thread, the previous one restored after, even
/// on panic.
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

// CLAUDE.md rule 4's scoped exception (R2201001, R6369000): this step's hold, set by `with_pool_hold`.
thread_local! {
    static POOL_HOLD: Cell<PoolHold> = const { Cell::new(PoolHold { rarity: false, format: None }) };
}

/// R2201001, R6369000: a step's pools hold out Legendary and Mythic cards (`rarity`) and prefer `format`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PoolHold {
    pub rarity: bool,
    pub format: Option<Format>,
}

impl PoolHold {
    pub fn of(state: &GameState) -> PoolHold {
        PoolHold {
            rarity: crate::state::holds_pools(state),
            format: state.format,
        }
    }
}

/// R6369000: this step's hold.
pub fn pool_hold() -> PoolHold {
    POOL_HOLD.with(Cell::get)
}

/// R2201001: whether this thread's step holds Legendary and Mythic cards out of pools.
pub fn pool_held() -> bool {
    pool_hold().rarity
}

/// R6369000: the format this step prefers.
pub fn pool_format() -> Option<Format> {
    pool_hold().format
}

/// R6369000: whether `def`'s set is in the step's format (every set with none).
pub fn in_pool_format(def: &CardDef) -> bool {
    pool_format().is_none_or(|format| format.holds(def.set))
}

/// R6369000: the members of `pool` that `fits` when any does, else all of it; untouched with no format.
pub fn prefer_format_by<T>(pool: Vec<T>, fits: impl Fn(&T) -> bool) -> Vec<T> {
    if pool_format().is_none() || !pool.iter().any(&fits) {
        return pool;
    }
    pool.into_iter().filter(|member| fits(member)).collect()
}

/// R6369000: `prefer_format_by` by set.
pub fn prefer_format(pool: Vec<&CardDef>) -> Vec<&CardDef> {
    prefer_format_by(pool, |def| in_pool_format(def))
}

/// R6369000: `pool`'s in-format members, then the rest, in order.
pub fn split_by_format<'a>(pool: &[&'a CardDef]) -> (Vec<&'a CardDef>, Vec<&'a CardDef>) {
    pool.iter().copied().partition(|def| in_pool_format(def))
}

/// R6369000: `rng.shuffle(pool)` (then `order`), in a format game each part of `split_by_format` on its own,
/// fits first, so the front holds every fit before any other card.
pub fn shuffle_preferring<'a>(
    rng: &mut Rng,
    pool: &[&'a CardDef],
    order: impl Fn(&mut Vec<&'a CardDef>),
) -> Vec<&'a CardDef> {
    if pool_format().is_none() {
        let mut shuffled = rng.shuffle(pool);
        order(&mut shuffled);
        return shuffled;
    }
    let (fits, rest) = split_by_format(pool);
    let mut first = rng.shuffle(&fits);
    order(&mut first);
    let mut then = rng.shuffle(&rest);
    order(&mut then);
    first.extend(then);
    first
}

/// R2201001: the rarities a held pool leaves out.
pub const HELD_RARITIES: [Rarity; 2] = [Rarity::Legendary, Rarity::Mythic];

/// R2201001: whether a held pool leaves `def` out.
pub fn held_out(def: &CardDef) -> bool {
    pool_held() && HELD_RARITIES.contains(&def.rarity)
}

/// R2201001, R6369000: `run` with pools held per `state`'s handicaps and format, the previous hold restored
/// after (even on panic), so a nested step (the AI's search, the autopilot) reads its own game's. Every
/// stepping entry point runs under it, and so does the view's Pareto hint (`pareto::pareto_hint_ids`,
/// R1844001).
pub fn with_pool_hold<T>(state: &GameState, run: impl FnOnce() -> T) -> T {
    holding(PoolHold::of(state), run)
}

/// R6369000: `run` with no format, for a pool that is not the catalog's (R4594009's played copies).
pub fn without_format<T>(run: impl FnOnce() -> T) -> T {
    holding(
        PoolHold {
            format: None,
            ..pool_hold()
        },
        run,
    )
}

pub(crate) fn holding<T>(hold: PoolHold, run: impl FnOnce() -> T) -> T {
    struct Restore(PoolHold);
    impl Drop for Restore {
        fn drop(&mut self) {
            POOL_HOLD.with(|cell| cell.set(self.0));
        }
    }
    let _restore = Restore(POOL_HOLD.with(|cell| cell.replace(hold)));
    run()
}

/// Panics on a missing def: every instance has one.
pub fn def_of<'a>(state: Option<&'a GameState>, def_id: &str) -> &'a CardDef {
    match find_def(state, def_id) {
        Some(def) => def,
        None => panic!("unknown defId \"{def_id}\": register the catalog first"),
    }
}

// §5.1's query function and the cost filters read (R65).

/// "Field Trap counts as Trap" (SPEC §8 #51, #85/R61, R35, R761): the types a pool, filter or query saying
/// "Trap" reads, lest #18 and #71 drop out. The pure crates' one list: acceptance.rs's
/// `trap_types_no_pure_crate_spells_out_the_trap_pair` fails on a hand-written pair.
pub const TRAP_TYPES: &[CardType] = &[CardType::Trap, CardType::FieldTrap];
/// The types standing in a backrow, a Field Trap a Trap too (SPEC §8 #51, #85/R61, R35, R5865704), read as a
/// set; the order is the badge's "Trap or Field Spell". acceptance.rs's
/// `backrow_types_no_pure_crate_spells_out_the_backrow_triple` fails on a hand-written triple.
pub const BACKROW_TYPES: &[CardType] = &[CardType::Trap, CardType::FieldTrap, CardType::FieldSpell];

/// R65 outside play: an embiggen card costs its base price, an X-cost card 0. Every pool and filter on a
/// *definition* reads this; in play, `mana::effective_cost`.
pub fn query_cost(def: &CardDef) -> i32 {
    match def.cost {
        CardCost::X => 0,
        CardCost::Fixed(cost) => cost,
        CardCost::Embiggen { base, .. } => base,
    }
}

/// §5.1's `catalog.query({type, cost, costRange, tags, notTags, rarity, set, excludeDefId})` plus identity
/// fields, each narrowing; `{}` is every non-token card (R380).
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
    /// R1444: only Luck-based cards (Meditative #101).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub luck_based: Option<bool>,
    /// R1178001: `true` asks for embiggen cards only, `false` forbids them (Meditative+ #22, #23).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embiggen: Option<bool>,
    /// R1080: the printed base attack and health asked for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats: Option<AttackHealth>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rarity: Option<OneOrMany<Rarity>>,
    /// Sets; absent is every set that ships (R380, R1420).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set: Option<OneOrMany<SetName>>,
    /// R387: never these definitions, by catalog id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclude_def_id: Option<OneOrMany<String>>,
    /// R382: tokens may come out beside the cards.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with_tokens: Option<bool>,
    /// Catalog ids named card by card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub def_id: Option<OneOrMany<String>>,
    /// §5.1: `true` asks for tokens only, `false` forbids them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<bool>,
    /// R1221: `true` asks for Tribute-cost cards only, `false` forbids them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tribute: Option<bool>,
    /// R1846000: `true` asks for BUSTED cards only (`is_busted`), `false` forbids them. R5558000: `true`
    /// is `complexity: "Busted"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub busted: Option<bool>,
    /// R1846000: likewise for complicated cards (`is_complicated`). R5558000: `true` is
    /// `complexity: ["Complicated", "Busted"]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub complicated: Option<bool>,
    /// R5558000: only cards whose level (`complexity_of`) is one of these; a card with none (fused,
    /// crafted, unlisted) never matches.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub complexity: Option<OneOrMany<Complexity>>,
    /// R1846001: `true` widens a set-less pool to every set (R380, R1420), single-player ones too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub every_set: Option<bool>,
    /// R1859005: `true` asks for `dealsDamage` cards only (R1748001), `false` forbids them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deals_damage: Option<bool>,
    /// R1878000: prints all these keywords on its base face (R1080); gained ones do not count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keywords: Option<Vec<KeywordKind>>,
    /// R3134001: only cards whose base face has this turn hook (`has_turn_hook`; Meditative #9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_hook: Option<TurnHookFilter>,
    /// R3538001: only cards whose tier of record is one of these.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<OneOrMany<CardTier>>,
    /// R3538002: `also` adds past versions; `only` draws them alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub past: Option<PastPool>,
    /// R3558005: only cards whose English name holds this, case-insensitively.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_contains: Option<String>,
    /// R3566007: `true` asks for cast-on-draw cards, `false` forbids them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cast_on_draw: Option<bool>,
    /// R3869003: only cards whose first declared target has this aim outright (Stinkyscape #143); an unset
    /// aim (R656) matches neither.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aim: Option<TargetAim>,
    /// R5239002 (FvH #100): only cards with one of these hooks (`has_hook`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hooks: Option<Vec<HookFilter>>,
    /// R5239002: the card must also match one of these queries, each by its own fields (`sub_query_matches`);
    /// empty matches nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub any_of: Option<Vec<CatalogQueryArgs>>,
}

/// R5239002: a hook `CatalogQueryArgs.hooks` asks for.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum HookFilter {
    /// A Death (`death`).
    Death,
    /// An Aura: board, hand or cost.
    Aura,
    /// A Cry (`cry`), Spells included.
    Cry,
}

/// R5239002: whether the base face's registered script has hook `which`.
fn has_hook(def: &CardDef, which: HookFilter) -> bool {
    crate::scripts::registered_entry(&def.id).is_some_and(|entry| match which {
        HookFilter::Death => entry.base.death.is_some(),
        HookFilter::Aura => {
            entry.base.aura.is_some() || entry.base.hand_aura.is_some() || entry.base.cost_aura.is_some()
        }
        HookFilter::Cry => entry.base.cry.is_some(),
    })
}

/// R5239002: whether a card the outer query passed matches one `anyOf` entry by the fields it names.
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
    /// R3538002: which past versions a pool adds.
    pub enum PastPool {
        Also = "also",
        Only = "only",
    }
}

string_union! {
    /// R5558000: a card's complexity level by R1846000's code lines (`complexity_of`), simplest first, each
    /// up to its `*_CODE_LINES` bound, a card on a bound on the lower level. Not `CardTier`, the win-rate
    /// tier (R3538001).
    pub enum Complexity {
        Simple = "Simple",
        Standard = "Standard",
        Involved = "Involved",
        Complicated = "Complicated",
        Busted = "Busted",
    }
}

/// R3134001: a turn hook `CatalogQueryArgs.turn_hook` asks for.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum TurnHookFilter {
    /// A Start of turn effect.
    Start,
    /// An End of turn effect.
    End,
    /// Either, or both.
    Either,
}

/// R3134001: whether the base face's registered script has the turn hook `which` names.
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

/// R1221: whether the base face's `tribute` flag is set, or R7203032's Tribute X.
fn has_tribute_cost(def: &CardDef) -> bool {
    crate::scripts::registered_entry(&def.id)
        .map(|entry| {
            entry
                .base
                .static_flags
                .as_ref()
                .is_some_and(|flags| flags.tribute.unwrap_or(0) > 0 || flags.tribute_x == Some(true))
        })
        .unwrap_or(false)
}

/// R3869003: the aim the base face's first target declares outright (`TargetDecl.aim`), if any.
fn declared_aim(def: &CardDef) -> Option<TargetAim> {
    crate::scripts::registered_entry(&def.id)
        .and_then(|entry| entry.base.targets.first().and_then(|target| target.aim))
}

/// R3566007: whether the base face's `cast_on_draw` flag is set.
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

/// §5.1: random pools hold no tokens unless the card names the pool (Token tag or rarity, `token: true`,
/// `defId`); `withTokens` (R382) adds them beside cards.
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

/// R382: a Fruit pool holds the five Grapes (`GRAPE_ODDS`) and the Tokens made "to be generated by any Fruit
/// card", no other Fruit token. A `POOL_TOKEN_TAGS` pool holds its tag's tokens (R1421).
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

/// R1444: the text that flips a coin, lower-cased.
pub const COIN_FLIP_WORDS: &str = "flip a coin";

/// MD-G1, R1444: prints Lucky on a face (§6.1) or flips a coin (R1440); granted Lucky (R1438) never counts.
pub fn is_luck_based(def: &CardDef) -> bool {
    [&def.base, &def.radiant].into_iter().any(|face| {
        has_keyword(&face.keywords, KeywordKind::Lucky) || face.text.to_lowercase().contains(COIN_FLIP_WORDS)
    })
}

/// R1178001: whether the printed cost has two prices (`CardCost::Embiggen`), whatever an instance costs.
pub fn is_embiggen_card(def: &CardDef) -> bool {
    matches!(def.cost, CardCost::Embiggen { .. })
}

/// R5694001: the text that offers a pick of outcomes (R81), lower-cased.
pub const CHOOSE_ONE_WORDS: &str = "choose one";

/// R5694001: the text that rolls a die, lower-cased.
pub const DIE_ROLL_WORDS: &str = "-sided die";

/// R5694001: what a sentence of a card's text that casts a Call to Chaos names, lower-cased.
pub const CAST_WORD: &str = "cast";
pub const CALL_TO_CHAOS_WORDS: &str = "call to chaos";

fn face_texts(def: &CardDef) -> [String; 2] {
    [def.base.text.to_lowercase(), def.radiant.text.to_lowercase()]
}

/// R5694001: whether the printed cost is X (R348).
pub fn is_x_cost_card(def: &CardDef) -> bool {
    matches!(def.cost, CardCost::X)
}

/// R5694001: whether either face's text offers "Choose one".
pub fn is_choose_one_card(def: &CardDef) -> bool {
    face_texts(def).iter().any(|text| text.contains(CHOOSE_ONE_WORDS))
}

/// R5694001: whether either face's text rolls a die.
pub fn rolls_a_die(def: &CardDef) -> bool {
    face_texts(def).iter().any(|text| text.contains(DIE_ROLL_WORDS))
}

/// R5694001: Dice and coins: luck (R1444: Lucky, or a coin flip) or a die roll.
pub fn rolls_dice_or_coins(def: &CardDef) -> bool {
    is_luck_based(def) || rolls_a_die(def)
}

/// R5694001: whether the card is a Call to Chaos (its tag) or a sentence of either face's text casts one.
pub fn casts_call_to_chaos(def: &CardDef) -> bool {
    def.tags.contains(&Tag::CallToChaos)
        || face_texts(def).iter().any(|text| {
            text.split('.')
                .any(|sentence| sentence.contains(CAST_WORD) && sentence.contains(CALL_TO_CHAOS_WORDS))
        })
}

/// R8850000: either face prints Crit.
pub fn prints_crit(def: &CardDef) -> bool {
    [&def.base, &def.radiant]
        .into_iter()
        .any(|face| has_keyword(&face.keywords, KeywordKind::Crit))
}

/// R8856001: the cards whose own printed chance, range or random list the record is told of, with no Call to
/// Chaos, coin, "-sided die" or Crit in their words.
pub const CHANCE_DEF_IDS: [&str; 48] = [
    "battlegrounds-050",
    "battlegrounds-069",
    "classic-042",
    "classicplus-040",
    "classicplus-053",
    "core-023",
    "core-042",
    "felinorsvshumans-025",
    "infiniteassault-025-1",
    "infiniteassault-047",
    "meditative-021",
    "meditative-036",
    "meditative-039-1",
    "meditative-049-1",
    "meditative-081",
    "meditative-097-2",
    "meditative-097-8",
    "meditative-102",
    "stinkyscape-007",
    "stinkyscape-022",
    "stinkyscape-039",
    "stinkyscape-046",
    "stinkyscape-102",
    "stinkyscape-112",
    "stinkyscape-112-1",
    "stinkyscape-142",
    "stinkyscape-145",
    "stinkyscape-153",
    "stinkyscape-158",
    "stinkyscape-164",
    "stinkyscape-166",
    "stinkyscape-167",
    "stinkyscape-174",
    "stinkyscapeplus-020",
    "stinkyscapeplus-052",
    "stinkyscapeplus-053",
    "stinkyscapeplus-054",
    "stinkyscapeplus-055",
    "stinkyscapeplus-059",
    "stinkyscapeplus-132",
    "traininggrounds-049",
    "vainglorious-051",
    "vainglorious-074",
    "vainglorious-082",
    "vainglorious-170",
    "vainglorious-182",
    "vainglorious-192",
    "vainglorious-206",
];

/// R8850003: whether the definition rolls outcomes the statistics read.
pub fn rolls_outcomes(def: &CardDef) -> bool {
    CHANCE_DEF_IDS.contains(&def.id.as_str())
        || def.tags.contains(&Tag::CallToChaos)
        || face_texts(def).iter().any(|text| text.contains(COIN_FLIP_WORDS))
        || rolls_a_die(def)
        || prints_crit(def)
}

/// R5694001: whether a play of the card has several possible outcomes.
pub fn has_several_outcomes(def: &CardDef) -> bool {
    is_embiggen_card(def)
        || is_choose_one_card(def)
        || casts_call_to_chaos(def)
        || rolls_dice_or_coins(def)
        || rolls_outcomes(def)
}

/// R674, R1857001: cards only a rule makes, in no deck or unnamed pool: Glitch (R673) and the Dormant
/// Starship (R1852000); the rare rolls' (R8190008, R8566018).
pub const RULE_MADE_DEF_IDS: [&str; 6] = [
    GLITCH_DEF_ID,
    DORMANT_STARSHIP_DEF_ID,
    COSMIC_JADE_DEF_ID,
    WARHERO_TAG_DEF_ID,
    crate::config::DRONE_CORE_XXX_DEF_ID,
    crate::config::ANCIENT_FLEET_MAP_DEF_ID,
];

/// R674, R1857001: whether `def` is rule-made.
pub fn made_by_a_rule(def: &CardDef) -> bool {
    RULE_MADE_DEF_IDS.contains(&def.id.as_str())
}

/// R3538002, R9157000: whether a query's `entry` names `def_id`: the id itself, or the card it is
/// (`identity_of`), a past id's included.
fn names_card(entry: &str, def_id: &str) -> bool {
    let own = identity_of(def_id);
    entry == def_id
        // The prefix first: a query asks this of every card.
        || (own.starts_with(entry)
            && (entry == own || (split_past_id(entry).is_none() && past_card_of(own) == entry)))
}

/// The plain fields `matches_query` compares, asked first: most of the catalog falls here.
fn may_match(def: &CardDef, args: &CatalogQueryArgs) -> bool {
    fn holds<T: PartialEq>(asked: &Option<OneOrMany<T>>, own: &T) -> bool {
        let asked = as_list(asked);
        asked.is_empty() || asked.contains(own)
    }
    holds(&args.type_, &def.type_)
        && holds(&args.rarity, &def.rarity)
        && holds(&args.set, &def.set)
        && args
            .tags
            .as_ref()
            .is_none_or(|tags| tags.iter().all(|tag| def.tags.contains(tag)))
}

fn matches_query(def: &CardDef, args: &CatalogQueryArgs, tokens_allowed: bool) -> bool {
    // R674: Glitch is in no pool, even one taking every token (R673). R1857001: nor the Dormant Starship.
    if made_by_a_rule(def) && !as_list(&args.def_id).contains(&def.id) {
        return false;
    }
    // R2201001: held pools leave out Legendary and Mythic; a one-card `defId` lookup is not held.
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
        // R1420: a pool naming no set or `defId` draws from shipping sets. R1846001: `everySet` adds the
        // single-player ones.
        if as_list(&args.def_id).is_empty() && !set_is_open(def.set) && !every_set_takes(args, def.set) {
            return false;
        }
    } else if !sets.contains(&def.set) {
        return false;
    }

    // R3538002: a card id in `defId` names its past ids too, and R9157000 the card with others fused in.
    let def_ids = as_list(&args.def_id);
    if !def_ids.is_empty() && !def_ids.iter().any(|entry| names_card(entry, &def.id)) {
        return false;
    }
    // R387, §5.1: never the generating card, nor its past ids (R3538002).
    if as_list(&args.exclude_def_id)
        .iter()
        .any(|entry| names_card(entry, &def.id))
    {
        return false;
    }
    // R3538001: the tier of record must be one asked.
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
    // R5558000: `busted` and `complicated` alias levels of `complexity_of`; `false` forbids them.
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
    // R5558000: a card with no level never matches.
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
    // R3869003: `aim` reads the first declared target.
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
    // R5239002: `hooks` too, any one enough.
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
    // R3558005: `nameContains`, case-insensitively.
    if let Some(part) = &args.name_contains
        && !def.name.to_ascii_lowercase().contains(&part.to_ascii_lowercase())
    {
        return false;
    }
    // R1080: `stats` reads the printed base face.
    if let Some(wanted) = args.stats
        && (def.base.attack != Some(wanted.attack) || def.base.health != Some(wanted.health))
    {
        return false;
    }

    // R65: costs out of play.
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

/// R77, R102: the ids a definition stands for when it generates: its own, or a fused one's every ingredient
/// (R179), so it never generates what it was made from (B4.1 rule 2).
pub fn self_def_ids(state: Option<&GameState>, def_id: &str) -> Vec<String> {
    match fused_id_parts(state, def_id) {
        None => vec![def_id.to_string()],
        Some(ingredients) => ingredients
            .iter()
            .flat_map(|id| self_def_ids(state, id))
            .collect(),
    }
}

/// R179: the ingredient ids a fused id names, split at top-level `+`, Radiant marks dropped (R469);
/// `fuse::fused_ingredients` adds R77's minimum.
pub fn fused_id_parts(state: Option<&GameState>, def_id: &str) -> Option<Vec<String>> {
    fused_id_specs(state, def_id).map(|specs| specs.into_iter().map(|spec| spec.def_id).collect())
}

/// R468: the mark after `t-<n>:` in a digest id.
pub const FUSED_DIGEST_MARK: &str = "#";

/// R469: the mark of a Radiant ingredient in a readable fused id.
pub const RADIANT_INGREDIENT_MARK: &str = "*";

/// `/^t-\d+:/`'s length, or `None` for a non-fused id.
pub fn fused_head_len(def_id: &str) -> Option<usize> {
    let rest = def_id.strip_prefix("t-")?;
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 || rest.as_bytes().get(digits) != Some(&b':') {
        return None;
    }
    Some("t-".len() + digits + 1)
}

/// R9157000: marks a readable fused id's kept ingredient, and precedes a digest id's identity.
pub const KEPT_INGREDIENT_MARK: &str = "!";

/// R468: whether a fused id is a digest.
pub fn is_digest_id(def_id: &str) -> bool {
    match fused_head_len(def_id) {
        Some(head) => def_id[head..].starts_with(FUSED_DIGEST_MARK),
        None => false,
    }
}

pub(crate) fn copy_spec(entry: &FusedIngredient) -> FusedIngredient {
    let mark = |flag: Option<bool>| flag.filter(|set| *set);
    FusedIngredient {
        def_id: entry.def_id.clone(),
        radiant: mark(entry.radiant),
        kept: mark(entry.kept),
    }
}

/// One part of a readable fused id, bare of parentheses and marks.
#[derive(Clone, Copy)]
struct SpelledIngredient<'a> {
    def_id: &'a str,
    radiant: bool,
    kept: bool,
}

/// R179, R469, R9157000: a readable fused id's parts, split at top-level `+`; `None` for a digest, an
/// empty part or an id no Fuse minted.
fn spelled_ingredients(def_id: &str) -> Option<Vec<SpelledIngredient<'_>>> {
    let head = fused_head_len(def_id)?;
    if is_digest_id(def_id) {
        return None;
    }
    let bytes = def_id.as_bytes();
    let mut parts = Vec::new();
    let mut depth: i32 = 0;
    let mut start = head;
    for at in head..=bytes.len() {
        let ch = bytes.get(at).copied();
        if ch == Some(b'(') {
            depth += 1;
        } else if ch == Some(b')') {
            depth -= 1;
        } else if (ch == Some(b'+') && depth == 0) || at == bytes.len() {
            let part = &def_id[start..at];
            let (part, kept) = match part.strip_suffix(KEPT_INGREDIENT_MARK) {
                Some(rest) => (rest, true),
                None => (part, false),
            };
            let (part, radiant) = match part.strip_suffix(RADIANT_INGREDIENT_MARK) {
                Some(rest) => (rest, true),
                None => (part, false),
            };
            let name = part
                .strip_prefix('(')
                .and_then(|inner| inner.strip_suffix(')'))
                .unwrap_or(part);
            if name.is_empty() {
                return None;
            }
            parts.push(SpelledIngredient {
                def_id: name,
                radiant,
                kept,
            });
            start = at + 1;
        }
    }
    Some(parts)
}

/// R179, R468, R469: a fused id's ingredients in order, marks kept; a digest reads its definition's
/// `ingredients` (`None` without one).
pub fn fused_id_specs(state: Option<&GameState>, def_id: &str) -> Option<Vec<FusedIngredient>> {
    if is_digest_id(def_id) {
        let known = find_def(state, def_id)?.ingredients.as_ref()?;
        return Some(known.iter().map(copy_spec).collect());
    }
    let parts = spelled_ingredients(def_id)?;
    Some(
        parts
            .into_iter()
            .map(|part| FusedIngredient {
                def_id: part.def_id.to_string(),
                radiant: part.radiant.then_some(true),
                kept: part.kept.then_some(true),
            })
            .collect(),
    )
}

pub(crate) fn spelled_ingredient_count(def_id: &str) -> Option<usize> {
    spelled_ingredients(def_id).map(|parts| parts.len())
}

/// R9157000: the card `def_id` is: a fusion's kept ingredient, walked down, else itself (R9157001's Fused
/// tokens too). "Is this card X" compares this, never `def_id`.
pub fn identity_of(def_id: &str) -> &str {
    let mut id = def_id;
    loop {
        let Some(head) = fused_head_len(id) else {
            return id;
        };
        let kept = if is_digest_id(id) {
            id[head..]
                .split_once(KEPT_INGREDIENT_MARK)
                .map(|(_, identity)| identity)
        } else {
            spelled_ingredients(id)
                .and_then(|parts| parts.iter().find(|part| part.kept).map(|part| part.def_id))
        };
        match kept {
            Some(kept) => id = kept,
            None => return id,
        }
    }
}

/// R9157000: whether `def_id` is card `wanted`, fused into or not. A fused `wanted` names itself alone.
pub fn is_card(def_id: &str, wanted: &str) -> bool {
    def_id == wanted || identity_of(def_id) == wanted
}

/// §5.1, R387: a pool never offers the generating card; `self_def_ids` are ADDED to the caller's exclusions,
/// so a fused card keeps its text's own (R77, R102).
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

/// §5's index as a number (SURFACE §4.4.4), token indexes last.
pub(crate) fn index_rank(index: &str) -> f64 {
    match index.parse::<f64>() {
        Ok(parsed) if parsed.is_finite() => parsed,
        _ => f64::INFINITY,
    }
}

/// B2.2: a set's place in `CATALOG_SETS` (R1420); unnamed sets last.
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

/// R1420: whether set-less pools and decks take `set`: shipping, or a testkit preview.
pub fn set_is_open(set: SetName) -> bool {
    set_ships(set) || previewed(set)
}

/// R1420, §2.6, §9.4 L3: whether a definition may be in a deck: a non-Token card of an open set, not
/// rule-made (R1857001).
pub fn deckable(def: &CardDef) -> bool {
    !def.is_token() && !made_by_a_rule(def) && set_is_open(def.set)
}

/// R1420: the given catalog's `deckable` definitions in its own order, unsorted (R767000).
pub fn deckable_pool(catalog: &CardDefs) -> impl Iterator<Item = &CardDef> {
    catalog.values().filter(|def| deckable(def))
}

/// R2204001, R2511001: the key a catalog Discover offers once; a definition naming its Core original
/// (`CardDef.snapshot_of`) shares it, as the v0.5.5–v0.5.7 catalogs do for Training Grounds #41–#60, so their
/// replays (R767000) offer what their games did. Decks hold both (R2511001).
pub fn pair_key(def: &CardDef) -> &str {
    def.snapshot_of.as_deref().unwrap_or(&def.id)
}

/// §5.1's single source of random pools and Discover, in a strict total order (`CATALOG_SETS`, §5 index, id)
/// so a seeded `rng.pick` replays identically (R58, R60, §9.3). Only the registered catalog is searched: no
/// fused or crafted results. `pool-probe` rotates each pool (#3117). R6369000: `prefer_format`ed.
pub fn query(args: &CatalogQueryArgs) -> Vec<&'static CardDef> {
    prefer_format(query_whole(args))
}

/// `query`'s strict total order: the set, the §5 index, the id.
fn pool_order(a: &CardDef, b: &CardDef) -> Ordering {
    let set_a = set_rank(a.set);
    let set_b = set_rank(b.set);
    if set_a != set_b {
        return set_a.cmp(&set_b);
    }
    // Compared, not subtracted: `Infinity - Infinity` is NaN, breaking the total order (R58, R60, §9.3).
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
}

/// R6369000: `query` before the format is preferred, for a draw that tops up past it or filters first.
pub fn query_whole(args: &CatalogQueryArgs) -> Vec<&'static CardDef> {
    let tokens_allowed = asks_for_tokens(args);
    let mut pool: Vec<&'static CardDef> = if args.past == Some(PastPool::Only) {
        Vec::new()
    } else {
        let wanted = |def: &&CardDef| may_match(def, args) && matches_query(def, args, tokens_allowed);
        match own_lists() {
            Some(lists) => {
                let ordered = lists.ordered.get_or_init(|| {
                    let mut ordered: Vec<&'static CardDef> = registered().values().collect();
                    ordered.sort_by(|a, b| pool_order(a, b));
                    ordered
                });
                ordered.iter().copied().filter(wanted).collect()
            }
            None => registered().values().filter(wanted).collect(),
        }
    };
    // R3538002: past versions join when asked.
    if args.past.is_some() {
        let def_ids = as_list(&args.def_id);
        for def in registered().values() {
            if !def_ids.is_empty() && !def_ids.iter().any(|entry| past_card_of(entry) == def.id) {
                continue;
            }
            let past = past_defs_of(&def.id);
            pool.extend(
                past.iter()
                    .copied()
                    .filter(|past| matches_query(past, args, tokens_allowed)),
            );
        }
    }
    // The own catalog is walked in that order already.
    if own_lists().is_none() || args.past.is_some() {
        pool.sort_by(|a, b| pool_order(a, b));
    }
    #[cfg(feature = "testkit")]
    crate::testkit::pool_probe::shift_pool(&mut pool);
    pool
}

// Grapes (C+ #65, #66; R382)

/// R960: one weighted match-rng roll over `table`; `lucky` extra rolls (§6.1 Lucky X) keep the later, better
/// entry.
pub fn roll_weighted(rng: &mut Rng, table: &[RollOdds], lucky: i32) -> String {
    // R2201001: a held game drops held entries and rolls the rest.
    let mut kept: Vec<RollOdds>;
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
    // R6369000: then entries outside the format, unless none is left.
    let table = if pool_format().is_some() {
        kept = prefer_format_by(table.to_vec(), |entry| {
            find_def(None, entry.def_id).is_some_and(in_pool_format)
        });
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
    // R5236020: net luck below 0 rerolls, keeping the worse.
    let index = if lucky == 0 {
        roll(rng)
    } else {
        rng.lucky(lucky, roll, |a, b| a.max(b))
    };
    let entry = table.get(index).or_else(|| table.last());
    entry.map(|entry| entry.def_id.to_string()).unwrap_or_default()
}

/// R382, BUILD §2: one Grape, rolled on `GRAPE_ODDS`.
pub fn roll_grape(rng: &mut Rng, lucky: i32) -> String {
    roll_weighted(rng, GRAPE_ODDS, lucky)
}

/// R7776000: one random Minion's id, a weighted roll of `MINION_ODDS` at net luck `lucky` (worst to best, so
/// luck above 0 keeps the rarer; R960, R987).
pub fn roll_minion(rng: &mut Rng, lucky: i32) -> String {
    roll_weighted(rng, MINION_ODDS, lucky)
}

/// `GRAPE_ODDS`'s ids, re-rolled when picked (R382).
fn is_grape_def_id(def_id: &str) -> bool {
    GRAPE_ODDS.iter().any(|grape| grape.def_id == def_id)
}

/// R673: the Glitch roll reads the match's System plays.
pub type GlitchOdds = GameState;

// R3563000: random cards unique within one run.

/// R3563000: one run's draws of each catalog id.
pub type DrawTally = IndexMap<String, u32>;

/// R3563000: the testkit's unique-draws override, if any.
#[cfg(feature = "testkit")]
fn test_unique_draws() -> Option<bool> {
    crate::testkit::unique_draws::unique_draws_override()
}

/// R3563000: no override without the testkit.
#[cfg(not(feature = "testkit"))]
fn test_unique_draws() -> Option<bool> {
    None
}

/// R3563000: whether random draws are unique within a run (override, else `UNIQUE_RANDOM_DRAWS`).
pub fn unique_draws() -> bool {
    test_unique_draws().unwrap_or(UNIQUE_RANDOM_DRAWS)
}

/// R3563000: the run's draws of `def_id`.
pub fn times_drawn(tally: &DrawTally, def_id: &str) -> u32 {
    tally.get(def_id).copied().unwrap_or(0)
}

/// R3563000: count a draw while unique draws hold.
pub fn record_draw(tally: &mut DrawTally, def_id: &str) {
    if unique_draws() {
        *tally.entry(def_id.to_string()).or_default() += 1;
    }
}

/// R3563000: the pool's least-drawn cards, in pool order.
pub fn least_drawn<'a>(pool: &[&'a CardDef], tally: &DrawTally) -> Vec<&'a CardDef> {
    let Some(fewest) = pool.iter().map(|def| times_drawn(tally, &def.id)).min() else {
        return Vec::new();
    };
    pool.iter()
        .filter(|def| times_drawn(tally, &def.id) == fewest)
        .copied()
        .collect()
}

/// R6369000: the least-drawn fits, unless a card outside the format is drawn fewer times.
pub fn least_drawn_preferring<'a>(pool: &[&'a CardDef], tally: &DrawTally) -> Vec<&'a CardDef> {
    if pool_format().is_none() {
        return least_drawn(pool, tally);
    }
    let fits = least_drawn(&prefer_format(pool.to_vec()), tally);
    let whole = least_drawn(pool, tally);
    let fewest = |list: &[&CardDef]| list.first().map(|def| times_drawn(tally, &def.id));
    if fewest(&whole) < fewest(&fits) {
        whole
    } else {
        fits
    }
}

/// R3563000: draw one card, evenly among the least-drawn with unique draws, else `rng.pick`. R6369000: the
/// format's fits first (`least_drawn_preferring`), so a run tops up past them once they are drawn.
pub fn pick_unique<'a>(rng: &mut Rng, pool: &[&'a CardDef], tally: &mut DrawTally) -> Option<&'a CardDef> {
    if !unique_draws() {
        if pool_format().is_some() {
            return rng.pick(&prefer_format(pool.to_vec())).copied();
        }
        return rng.pick(pool).copied();
    }
    let fewest = least_drawn_preferring(pool, tally);
    let picked = rng.pick(&fewest).copied()?;
    record_draw(tally, &picked.id);
    Some(picked)
}

/// R382: `rng.pick`, a Grape re-rolled on `GRAPE_ODDS` (one extra draw); a hand or deck caller passes
/// `glitch` for R673.
pub fn pick_generated<'a>(
    rng: &mut Rng,
    pool: &[&'a CardDef],
    glitch: Option<&GlitchOdds>,
) -> Option<&'a CardDef> {
    pick_generated_unique(rng, pool, glitch, &mut DrawTally::new())
}

/// R3563000: `pick_generated` through the tally, counting the pick before R382's and R673's rolls.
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

/// R673: a hand or deck pick becomes Glitch at n/10000, n the match's System plays; drawn only when n > 0, so
/// other matches draw as before.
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

/// R8190000: whether the engine's rare rolls draw: only under a catalog holding Cosmic Jade.
pub fn rare_rolls_open(state: &GameState) -> bool {
    find_def(Some(state), crate::config::COSMIC_JADE_DEF_ID).is_some()
}

// R1846000: card metrics (Stinkyscape #109, #111).

/// R1846000: the compiled card metrics: each script's code lines (code above its tests), the two lists and
/// the extra-turn cards (#3116), sorted by id.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CardMetrics {
    /// Each script's code lines, by catalog id.
    pub code_lines: &'static [(&'static str, usize)],
    /// BUSTED: over `BUSTED_CODE_LINES`.
    pub busted: &'static [&'static str],
    /// Complicated: over `COMPLICATED_CODE_LINES`.
    pub complicated: &'static [&'static str],
    /// #3116, R846: cards whose script owes an extra turn (the AI prices them).
    pub extra_turn_cards: &'static [&'static str],
}

/// R1846000: the compiled card metrics.
static METRICS: OnceLock<CardMetrics> = OnceLock::new();

/// R1846000: register the compiled metrics, once; tests use `testkit::register_code_lines`.
pub fn register_card_metrics(metrics: CardMetrics) {
    let _ = METRICS.set(metrics);
}

/// R1846000: the card metrics, the testkit's first. R2173000: a fold's lists are its shipped catalog's when
/// kept.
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

/// R1846000: the override, else the compiled metrics.
fn build_card_metrics() -> CardMetrics {
    #[cfg(feature = "testkit")]
    if let Some(metrics) = crate::testkit::scenario::card_metrics_override() {
        return metrics;
    }
    METRICS.get().copied().unwrap_or_default()
}

/// R1846000: a card's code lines, if listed.
pub fn code_lines_of(def_id: &str) -> Option<usize> {
    let lines = card_metrics().code_lines;
    lines
        .binary_search_by(|(id, _)| (*id).cmp(def_id))
        .ok()
        .map(|at| lines[at].1)
}

/// R1846000: whether the script is over `BUSTED_CODE_LINES`; R5558000's Busted level.
pub fn is_busted(def_id: &str) -> bool {
    complexity_of(def_id) == Some(Complexity::Busted)
}

/// R1846000: whether the script is over `COMPLICATED_CODE_LINES`; R5558000's Complicated or Busted.
pub fn is_complicated(def_id: &str) -> bool {
    matches!(
        complexity_of(def_id),
        Some(Complexity::Complicated | Complexity::Busted)
    )
}

/// R5558000: the level of `lines` code lines; a script on a bound is on the lower level.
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

/// R5558000: the level `lists` give `def_id`. Lists holding only the BUSTED and complicated two (a version
/// before the levels) say only that a card in neither is at most Involved, so `fallback` is capped there;
/// with no `fallback` (a fused or crafted id) there is none.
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

/// R5558000: a definition's level by R1846000's code lines; `None` where `code_lines_of` is. Under a fold
/// (R2173000), the kept lists' level; a past id (R3538002), its version's kept level, else its card's now.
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

/// R5560000: `pool`'s lowest level holding `FUSE_SIMPLEST_MIN_POOL` cards, else its lowest.
pub fn simplest_level(pool: &[&CardDef]) -> Option<Complexity> {
    let levels: Vec<Complexity> = pool.iter().filter_map(|def| complexity_of(&def.id)).collect();
    let holding = |level: &Complexity| levels.iter().filter(|held| *held == level).count();
    Complexity::ALL
        .iter()
        .copied()
        .find(|level| holding(level) >= crate::config::FUSE_SIMPLEST_MIN_POOL)
        .or_else(|| levels.iter().min().copied())
}

/// R5239009 (FvH #114): whether the script is at most `SIMPLE_CODE_LINES` (R1846000); unlisted is not.
/// R5558000: under a fold whose version kept its simple list, that list's.
pub fn is_simple(def_id: &str) -> bool {
    if let Some(simple) = folding()
        .and_then(ShippedCatalog::card_lists)
        .and_then(|lists| lists.simple.as_ref())
    {
        return simple.binary_search(&def_id).is_ok();
    }
    code_lines_of(def_id).is_some_and(|lines| lines <= crate::config::SIMPLE_CODE_LINES)
}

/// #3116, R846: whether the script owes an extra turn (the build's list, even folding).
pub fn is_extra_turn_card(def_id: &str) -> bool {
    build_card_metrics()
        .extra_turn_cards
        .binary_search(&def_id)
        .is_ok()
}

/// R1846001: whether `everySet` takes `set`: a single-player one.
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

    /// The providers' one card and version, unique in this binary.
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

    #[test]
    fn deckable_pool_keeps_the_given_catalogs_deckable_cards_in_its_own_order() {
        use super::{deckable_pool, set_is_open};
        use crate::config::GLITCH_DEF_ID;
        use crate::wire::SetName;

        assert!(
            !set_is_open(SetName::Boss),
            "premise: the Boss set is closed to decks"
        );
        let card = |id: &str, index: &str, set: &str, token: bool| -> (String, CardDef) {
            let face = serde_json::json!({ "text": "", "keywords": [] });
            let def: CardDef = serde_json::from_value(serde_json::json!({
                "id": id, "index": index, "name": id, "set": set, "type": "Spell",
                "rarity": "Common", "cost": 1, "tags": [], "token": token, "base": face, "radiant": face,
            }))
            .expect("a card definition");
            (id.to_string(), def)
        };
        let defs: CardDefs = [
            card("pool-z-late", "99", "Core", false),
            card("pool-token", "5", "Core", true),
            card(GLITCH_DEF_ID, "6", "Core", false),
            card("pool-boss", "7", "Boss", false),
            card("pool-a-early", "1", "Core", false),
        ]
        .into_iter()
        .collect();
        let ids: Vec<&str> = deckable_pool(&defs).map(|def| def.id.as_str()).collect();
        assert_eq!(ids, ["pool-z-late", "pool-a-early"]);
    }

    fn kept() -> &'static CardScripts {
        static KEPT: OnceLock<CardScripts> = OnceLock::new();
        KEPT.get_or_init(CardScripts::default)
    }

    /// Fixture providers.
    fn provide() {
        register_shipped(|version| (version == SHIPPED_VERSION).then(provided_catalog));
        register_past_versions(PastVersions {
            ids: |card, version, past| {
                if card == CARD && version == "v2" && past {
                    vec![format!("{CARD}@v1")]
                } else {
                    Vec::new()
                }
            },
            def: |_| None,
            defs: |_, _| None,
            kept: |past_id| (past_id == format!("{CARD}@v1")).then(kept),
            record: |card, _| (card == CARD).then_some((600, 1000)),
            lists: |_| None,
        });
    }

    /// R767000, R1266000, R2173000: a shipped catalog is found by version with its parts, lists sorted
    /// (#3836).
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

    /// R3538002, R3538000 (#3836).
    #[test]
    fn r3538002_r3538000_the_past_versions_provider_answers_ids_kept_scripts_and_the_record() {
        provide();
        assert_eq!(past_ids_of(&format!("{CARD}@v2")), vec![format!("{CARD}@v1")]);
        assert!(past_scripts(&format!("{CARD}@v1")).is_some_and(|scripts| std::ptr::eq(scripts, kept())));
        assert_eq!(past_record(CARD, "v2"), Some((600, 1000)));
        assert_eq!(win_rate_of_record(&format!("{CARD}@v2")), Some((600, 1000)));
    }

    /// R3538002 (#3836).
    #[test]
    fn r3538002_a_crafted_id_is_no_past_id_whatever_it_holds() {
        assert_eq!(split_past_id(&format!("{CRAFT_ID_PREFIX}x@v1")), None);
        assert_eq!(split_past_id("card@v1"), Some(("card", "v1")));
    }

    fn hash_of<T: Hash>(value: T) -> u64 {
        IdHash::default().hash_one(value)
    }

    /// The hasher keeps two thousand catalog-shaped ids apart (#3836).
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

    /// `finish` spreads every byte: a thousand ids fill as many of 1024 buckets as a random hash (632; these
    /// 634).
    #[test]
    fn the_id_hasher_spreads_ids_over_a_tables_low_bits() {
        let mut buckets: Vec<u64> = (0..1000)
            .map(|n| hash_of(format!("classic-plus-{n:03}")) & 1023)
            .collect();
        buckets.sort_unstable();
        buckets.dedup();
        assert!(buckets.len() >= 550, "{} buckets", buckets.len());
    }

    /// Each write folds in, remainder length too, so `ab` and `ab` plus a zero byte differ.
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
