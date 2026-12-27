//! Script registry (M4-T2; test fixtures, BUILD §0): static data, not game state (SURFACE §3, §8). An
//! unregistered fused or crafted id (R77, R179) is built from `state.transient_defs`, so lookups take the
//! state.

use std::borrow::Cow;
use std::sync::{Arc, OnceLock};

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::catalog::IdHash;
use crate::config::FUSE_MIN_INGREDIENTS;
use crate::id_table::{IdTable, Place};
use crate::script::{CardScripts, Script, StaticFlags, empty_script};
use crate::state::{CardInstance, GameState};
use crate::texts::{CardText, FaceText, Feature};
use crate::triggers::TriggerZone;
use crate::wire::GameEventType;
use crate::wire::catalog_types::FusedIngredient;

/// The production registry (SURFACE §3: a set-once static).
static REGISTERED: OnceLock<Registry> = OnceLock::new();

/// Each card's id and what builds its scripts (`jackioh_cards::REGISTRY`): a pure function that reads neither
/// this registry nor the catalog.
pub type ScriptTable = &'static [(&'static str, fn() -> CardScripts)];

/// A card's scripts and what they declare.
struct Built {
    scripts: CardScripts,
    text: CardText,
}

/// A registered card, built on its first read (R9647001).
struct Entry {
    build: fn() -> CardScripts,
    built: OnceLock<Built>,
}

impl Entry {
    fn built(&self) -> &Built {
        self.built.get_or_init(|| {
            let scripts = (self.build)();
            Built {
                text: CardText::of(&scripts.base, &scripts.radiant),
                scripts,
            }
        })
    }
}

/// The scripts by id, hashed by `IdHasher`, and #9284's table of their places, read first.
pub(crate) struct Registry {
    map: IndexMap<String, Entry, IdHash>,
    table: IdTable,
}

impl Registry {
    fn new(scripts: ScriptTable) -> Registry {
        let map: IndexMap<String, Entry, IdHash> = scripts
            .iter()
            .map(|(id, build)| {
                let entry = Entry {
                    build: *build,
                    built: OnceLock::new(),
                };
                ((*id).to_string(), entry)
            })
            .collect();
        Registry {
            table: IdTable::new(map.keys().map(String::as_str)),
            map,
        }
    }

    fn get(&self, def_id: &str) -> Option<&CardScripts> {
        self.map.get(def_id).map(|entry| &entry.built().scripts)
    }

    fn at(&self, at: usize) -> Option<&Built> {
        self.map.get_index(at).map(|(_, entry)| entry.built())
    }
}

/// The testkit's thread-local registry (SURFACE §8).
#[cfg(feature = "testkit")]
fn override_map() -> Option<&'static IndexMap<String, CardScripts>> {
    crate::testkit::scenario::scripts_override()
}

#[cfg(not(feature = "testkit"))]
fn override_map() -> Option<&'static IndexMap<String, CardScripts>> {
    None
}

/// Set once (SURFACE §3); later calls are no-ops, for `jackioh_cards::register_all()`'s idempotence. It builds no
/// script: `init()` on the page is one uninterrupted task (R9647001).
pub fn register_scripts(scripts: ScriptTable) {
    let _ = REGISTERED.set(Registry::new(scripts));
}

/// The folding catalog's kept script (R767000), else the testkit's, else production; never a fused id.
/// R3538002: a past id's version's kept script, else its card's.
pub fn registered_entry(def_id: &str) -> Option<&'static CardScripts> {
    // The build's own first, where nearly every read ends (#9284).
    if crate::catalog::folding().is_none()
        && override_map().is_none()
        && let Some(registry) = REGISTERED.get()
    {
        match registry.table.place_of(def_id) {
            Place::At(at) => return registry.at(at).map(|built| &built.scripts),
            Place::Nowhere => return None,
            Place::Unread => {}
        }
    }
    // R3538002: not the folding kept map; `kept` applies R767000's covering rule itself.
    if crate::catalog::split_past_id(def_id).is_some() {
        if let Some(kept) = crate::catalog::past_scripts(def_id) {
            return Some(kept);
        }
        let card = crate::catalog::past_card_of(def_id);
        return match override_map() {
            Some(over) => over.get(card),
            None => REGISTERED.get().and_then(|registry| registry.get(card)),
        };
    }
    if let Some(kept) = crate::catalog::folding_script(def_id) {
        return Some(kept);
    }
    match override_map() {
        Some(over) => over.get(def_id),
        None => REGISTERED.get().and_then(|registry| registry.get(def_id)),
    }
}

/// The build's own registry, unless a replay's kept scripts (R767000) or a test's are read instead.
pub(crate) fn own_registry() -> Option<&'static Registry> {
    if crate::catalog::folding().is_some() || override_map().is_some() {
        return None;
    }
    REGISTERED.get()
}

/// The place in the build's own registry of the card's own `def_id`.
fn own_place(card: &CardInstance) -> Option<(&'static Registry, usize)> {
    let registry = own_registry()?;
    match registry.table.place_of(&card.def_id) {
        Place::At(at) => Some((registry, at)),
        _ => None,
    }
}

/// `registered_entry` of the card's own `def_id`.
fn registered_card_entry(card: &CardInstance) -> Option<&'static CardScripts> {
    match own_place(card) {
        Some((registry, at)) => registry.at(at).map(|built| &built.scripts),
        None => registered_entry(&card.def_id),
    }
}

/// `read` of what the running face of `instance` (`instance_script`) declares.
pub(crate) fn read_text<R>(
    state: &GameState,
    instance: &CardInstance,
    read: impl FnOnce(&FaceText) -> R,
) -> R {
    if instance.vanilla || crate::alt_play::is_dormant(instance) {
        return read(&FaceText::default());
    }
    if crate::subsystems::unit_text::text_copied_by(instance).is_none() {
        if let Some((registry, at)) = own_place(instance)
            && let Some(built) = registry.at(at)
        {
            return read(built.text.face(instance.radiant));
        }
        if let Some(entry) = fused_entry(state, &instance.def_id) {
            return read(entry.text.face(instance.radiant));
        }
    }
    read(&FaceText::of(&instance_script(state, instance)))
}

/// Whether the running face of `instance` declares `feature`: `script_of(state, instance)`'s field is set.
pub fn declares(state: &GameState, instance: &CardInstance, feature: Feature) -> bool {
    read_text(state, instance, |text| text.has(feature))
}

/// `declares`, true too of a fused card, whose ingredients may be read one by one (`texts_of`).
pub(crate) fn may_declare(state: &GameState, instance: &CardInstance, feature: Feature) -> bool {
    declares(state, instance, feature)
        || (!instance.memory.is_empty() && crate::state::memory_of(instance, INGREDIENTS_KEY).is_some())
}

/// Whether the running face of `instance` prints a trigger answering `event` from `zone`.
pub(crate) fn prints_answer(
    state: &GameState,
    instance: &CardInstance,
    zone: TriggerZone,
    event: GameEventType,
) -> bool {
    read_text(state, instance, |text| text.answers(zone, event))
}

/// Joins to `into` what either face of `def_id` declares, and of each card fused into it (`texts_of`).
pub(crate) fn join_def_text(state: &GameState, def_id: &str, into: &mut FaceText) {
    if let Some(registry) = own_registry()
        && let Place::At(at) = registry.table.place_of(def_id)
        && let Some(built) = registry.at(at)
    {
        into.join(&built.text.either);
        return;
    }
    match fused_entry(state, def_id) {
        Some(entry) => into.join(&entry.text.either),
        None => {
            let scripts = scripts_ref(state, def_id);
            into.join(&CardText::of(&scripts.base, &scripts.radiant).either);
        }
    }
    let fused = state
        .transient_defs
        .get(def_id)
        .and_then(|def| def.ingredients.as_ref());
    for ingredient in fused.into_iter().flatten() {
        if ingredient.def_id != def_id {
            join_def_text(state, &ingredient.def_id, into);
        }
    }
}

/// Joins to `into` what either face of the card declares, and of the text it copied (R1850000), Vanilla or
/// not: it may lose either state.
pub(crate) fn join_card_text(state: &GameState, card: &CardInstance, into: &mut FaceText) {
    if let Some((copied, _)) = crate::subsystems::unit_text::text_copied_by(card) {
        join_def_text(state, copied, into);
    }
    match own_place(card).and_then(|(registry, at)| registry.at(at)) {
        Some(built) => into.join(&built.text.either),
        None => join_def_text(state, &card.def_id, into),
    }
}

/// Every entry, the testkit's or production's (empty before `register_scripts`); a copy, for tests to extend.
pub fn registered_scripts() -> IndexMap<String, CardScripts> {
    match override_map() {
        Some(over) => over.clone(),
        None => REGISTERED
            .get()
            .map(|registry| {
                registry
                    .map
                    .iter()
                    .map(|(id, entry)| (id.clone(), entry.built().scripts.clone()))
                    .collect()
            })
            .unwrap_or_default(),
    }
}

/// R179, R468: a fused id's ingredient count (readable `+` parts or a digest's definition list), else `None`.
fn fused_ingredient_count(state: &GameState, def_id: &str) -> Option<usize> {
    if crate::catalog::is_digest_id(def_id) {
        return state
            .transient_defs
            .get(def_id)
            .and_then(|def| def.ingredients.as_ref())
            .map(Vec::len);
    }
    crate::catalog::spelled_ingredient_count(def_id)
}

/// The registry a composition read from, by address (R767000's kept first, the testkit's leaked box,
/// production); 0 before any.
fn registry_identity() -> usize {
    if let Some(shipped) = crate::catalog::folding() {
        return std::ptr::from_ref(shipped) as usize;
    }
    match override_map() {
        Some(over) => std::ptr::from_ref(over) as usize,
        None => REGISTERED
            .get()
            .map_or(0, |registered| std::ptr::from_ref(registered) as usize),
    }
}

/// A fused definition's scripts and their ingredients.
#[derive(Clone)]
struct FusedEntry {
    ingredients: Option<Vec<FusedIngredient>>,
    base: Arc<Script>,
    radiant: Arc<Script>,
    text: CardText,
}

/// R179: fused scripts, composed once and shared (per read, C+ #74 cost seconds per AI decision).
///
/// Derived, never state: serde skips it, it compares equal, and `reduce` rebuilds it after JSON. An entry
/// answers only while its definition, ingredients and registry are unchanged (R179).
#[derive(Clone, Default)]
pub struct FusedScripts {
    registry: usize,
    entries: Arc<IndexMap<String, FusedEntry, IdHash>>,
}

impl FusedScripts {
    fn entry(&self, def_id: &str, ingredients: &Option<Vec<FusedIngredient>>) -> Option<&FusedEntry> {
        let entry = self.entries.get(def_id)?;
        (self.registry == registry_identity() && entry.ingredients == *ingredients).then_some(entry)
    }
}

impl PartialEq for FusedScripts {
    fn eq(&self, _other: &FusedScripts) -> bool {
        true
    }
}

impl std::fmt::Debug for FusedScripts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "FusedScripts({} composed)", self.entries.len())
    }
}

/// R179: compose what `state.fused_scripts` lacks (`reduce` on entry, a Fuse minting); it changes no answer.
pub fn sync_fused_scripts(state: &mut GameState) {
    let registry = registry_identity();
    let fresh = state.fused_scripts.registry != registry;
    let mut composed: Vec<(String, FusedEntry)> = Vec::new();
    for (def_id, def) in &state.transient_defs {
        if !fresh && state.fused_scripts.entry(def_id, &def.ingredients).is_some() {
            continue;
        }
        if fused_ingredient_count(state, def_id).is_none_or(|count| count < FUSE_MIN_INGREDIENTS) {
            continue;
        }
        let scripts = crate::subsystems::fuse::compose_fused_scripts(state, def);
        composed.push((
            def_id.clone(),
            FusedEntry {
                ingredients: def.ingredients.clone(),
                text: CardText::of(&scripts.base, &scripts.radiant),
                base: Arc::new(scripts.base),
                radiant: Arc::new(scripts.radiant),
            },
        ));
    }
    if !fresh && composed.is_empty() {
        return;
    }
    let mut entries = if fresh {
        IndexMap::default()
    } else {
        (*state.fused_scripts.entries).clone()
    };
    entries.extend(composed);
    state.fused_scripts = FusedScripts {
        registry,
        entries: Arc::new(entries),
    };
}

/// R77, R179: the state's (`sync_fused_scripts`) or composed now; the entry is checked before parsing the id
/// (same answer), so long fused ids are not re-walked on every read.
fn fused_scripts(state: &GameState, def_id: &str) -> Option<CardScripts> {
    let def = state.transient_defs.get(def_id)?;
    if let Some(entry) = state.fused_scripts.entry(def_id, &def.ingredients) {
        return Some(CardScripts {
            base: Script::clone(&entry.base),
            radiant: Script::clone(&entry.radiant),
        });
    }
    if fused_ingredient_count(state, def_id)? < FUSE_MIN_INGREDIENTS {
        return None;
    }
    Some(crate::subsystems::fuse::compose_fused_scripts(state, def))
}

/// The state's own entry for a fused `def_id`, while its definition is unchanged.
fn fused_entry<'a>(state: &'a GameState, def_id: &str) -> Option<&'a FusedEntry> {
    let def = state.transient_defs.get(def_id)?;
    state.fused_scripts.entry(def_id, &def.ingredients)
}

/// One face of `fused_scripts`.
fn fused_face(state: &GameState, def_id: &str, radiant: bool) -> Option<ScriptRef> {
    let def = state.transient_defs.get(def_id)?;
    if let Some(entry) = state.fused_scripts.entry(def_id, &def.ingredients) {
        let face = if radiant { &entry.radiant } else { &entry.base };
        return Some(ScriptRef::Composed(face.clone()));
    }
    if fused_ingredient_count(state, def_id)? < FUSE_MIN_INGREDIENTS {
        return None;
    }
    Some(ScriptRef::Composed(Arc::new(
        crate::subsystems::fuse::compose_fused_face(state, def, radiant),
    )))
}

/// A copy of what `scripts_ref` borrows.
pub fn scripts_for(state: &GameState, def_id: &str) -> CardScripts {
    scripts_ref(state, def_id).into_owned()
}

/// A looked-up script, borrowed from the registry or a fused card's (R77).
#[derive(Clone)]
pub enum ScriptRef {
    /// The registry's or the shared empty one.
    Static(&'static Script),
    /// A fused card's.
    Composed(Arc<Script>),
}

impl std::ops::Deref for ScriptRef {
    type Target = Script;

    fn deref(&self) -> &Script {
        match self {
            ScriptRef::Static(script) => script,
            ScriptRef::Composed(script) => script,
        }
    }
}

/// Borrowed from the registry, built from the state (fused, crafted), or empty.
pub fn scripts_ref(state: &GameState, def_id: &str) -> Cow<'static, CardScripts> {
    if let Some(entry) = registered_entry(def_id) {
        return Cow::Borrowed(entry);
    }
    if let Some(scripts) = fused_scripts(state, def_id) {
        return Cow::Owned(scripts);
    }
    Cow::Owned(crafted_scripts(state, def_id).unwrap_or_default())
}

/// One face, as `scripts_ref` borrows.
pub fn face_ref(state: &GameState, def_id: &str, radiant: bool) -> ScriptRef {
    face_in(state, registered_entry(def_id), def_id, radiant)
}

/// `face_ref`, with the registry's `entry` for `def_id` in hand.
fn face_in(state: &GameState, entry: Option<&'static CardScripts>, def_id: &str, radiant: bool) -> ScriptRef {
    if let Some(entry) = entry {
        return ScriptRef::Static(if radiant { &entry.radiant } else { &entry.base });
    }
    if let Some(face) = fused_face(state, def_id, radiant) {
        return face;
    }
    crafted_face(state, def_id, radiant).unwrap_or_else(|| ScriptRef::Static(shared_empty_script()))
}

/// R882 (ME-CRAFT): rebuilt from the recipe; uncached, as it walks at most eight effects.
fn crafted_scripts(state: &GameState, def_id: &str) -> Option<CardScripts> {
    if !def_id.starts_with(crate::config::CRAFT_ID_PREFIX) {
        return None;
    }
    let def = state.transient_defs.get(def_id)?;
    let recipe = def.craft.as_ref()?;
    Some(crate::subsystems::craft::compile_crafted_scripts(recipe))
}

/// One face of `crafted_scripts`.
fn crafted_face(state: &GameState, def_id: &str, radiant: bool) -> Option<ScriptRef> {
    let scripts = crafted_scripts(state, def_id)?;
    Some(ScriptRef::Composed(Arc::new(if radiant {
        scripts.radiant
    } else {
        scripts.base
    })))
}

/// The shared empty script a Vanilla runs.
fn shared_empty_script() -> &'static Script {
    static EMPTY: OnceLock<Script> = OnceLock::new();
    EMPTY.get_or_init(empty_script)
}

/// The running face: radiant once Radiant (§5.2). A Vanilla runs none (§6.3, R115): this is the one place a
/// script is read off an instance; a continuation parked earlier resumes by def id (`prompts::run_resume`)
/// and finishes. R1850000: a copier runs the copied text.
fn instance_script(state: &GameState, instance: &CardInstance) -> ScriptRef {
    if instance.vanilla || crate::alt_play::is_dormant(instance) {
        return ScriptRef::Static(shared_empty_script());
    }
    match crate::subsystems::unit_text::text_copied_by(instance) {
        Some((def_id, radiant)) => face_ref(state, def_id, radiant),
        None => face_in(
            state,
            registered_card_entry(instance),
            &instance.def_id,
            instance.radiant,
        ),
    }
}

/// A def id or an instance.
pub trait ScriptKey {
    type Scripts;
    fn scripts_in(self, state: &GameState) -> Self::Scripts;
}

impl ScriptKey for &str {
    type Scripts = CardScripts;
    fn scripts_in(self, state: &GameState) -> CardScripts {
        scripts_for(state, self)
    }
}

impl ScriptKey for &String {
    type Scripts = CardScripts;
    fn scripts_in(self, state: &GameState) -> CardScripts {
        scripts_for(state, self)
    }
}

impl ScriptKey for &CardInstance {
    type Scripts = ScriptRef;
    fn scripts_in(self, state: &GameState) -> ScriptRef {
        instance_script(state, self)
    }
}

impl ScriptKey for &mut CardInstance {
    type Scripts = ScriptRef;
    fn scripts_in(self, state: &GameState) -> ScriptRef {
        instance_script(state, self)
    }
}

/// A catalog id's `CardScripts`, a fused/crafted one composed from the state (SURFACE §6.6), or an instance's
/// running face (none if Vanilla).
pub fn script_of<K: ScriptKey>(state: &GameState, key: K) -> K::Scripts {
    key.scripts_in(state)
}

/// A looked-up script's static flags, read in place: `StaticFlags` is large and a caller reads a field or two.
#[derive(Clone)]
pub struct FlagsRef(ScriptRef);

impl std::ops::Deref for FlagsRef {
    type Target = StaticFlags;

    fn deref(&self) -> &StaticFlags {
        self.0.flags()
    }
}

/// The running face's static flags; none for a Vanilla card. R1850000: a copier's are the copied text's.
pub fn flags_of(state: &GameState, instance: &CardInstance) -> FlagsRef {
    FlagsRef(instance_script(state, instance))
}

/// R77, R102: each ingredient's paid price on a kept fused card (§6.3 Embiggen, R65), in ingredient order, so
/// a "paid 4" text (#46, #84, #59) reads its own; a fused ingredient's is its `parts`. Absent when all paid
/// the kept card's (R77); memory, reset off the field (R78).
pub const INGREDIENTS_KEY: &str = "__ingredients";

/// One ingredient's `INGREDIENTS_KEY` record.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IngredientRecord {
    pub def_id: String,
    pub embiggened: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parts: Option<Vec<IngredientRecord>>,
}

fn records_from(raw: Option<&Value>) -> Option<Vec<IngredientRecord>> {
    let list = raw?.as_array()?;
    Some(
        list.iter()
            .filter_map(|entry| {
                let record = entry.as_object()?;
                let def_id = record.get("defId")?.as_str()?;
                let parts = records_from(record.get("parts"));
                Some(IngredientRecord {
                    def_id: def_id.to_string(),
                    embiggened: record.get("embiggened") == Some(&Value::Bool(true)),
                    parts,
                })
            })
            .collect(),
    )
}

/// The recorded ingredient prices, or `None`.
pub fn ingredients_of(instance: &CardInstance) -> Option<Vec<IngredientRecord>> {
    records_from(instance.memory.get(INGREDIENTS_KEY))
}

/// R102: the text at `path` (one index per fusion level, `work::PART_KEY`) was paid for; unrecorded, its own.
pub fn ingredient_paid(instance: &CardInstance, path: &[usize]) -> bool {
    let mut records = ingredients_of(instance);
    let mut paid = instance.embiggened == Some(true);
    for &index in path {
        let Some(record) = records.as_ref().and_then(|list| list.get(index)).cloned() else {
            return paid;
        };
        paid = record.embiggened;
        records = record.parts;
    }
    paid
}

/// R102: the card at ingredient `index`'s price and record, for a "this" hook (§10.4's aura).
pub fn as_ingredient(instance: &CardInstance, index: usize) -> CardInstance {
    let Some(record) = ingredients_of(instance).and_then(|list| list.get(index).cloned()) else {
        return instance.clone();
    };
    let mut memory = instance.memory.clone();
    match record.parts {
        None => {
            memory.shift_remove(INGREDIENTS_KEY);
        }
        Some(parts) => {
            let parts = serde_json::to_value(parts).unwrap_or(Value::Null);
            memory.insert(INGREDIENTS_KEY.to_string(), parts);
        }
    }
    CardInstance {
        embiggened: Some(record.embiggened),
        memory,
        ..instance.clone()
    }
}

/// A Fuse's `INGREDIENTS_KEY` record for its kept card.
pub fn ingredient_record(kept: &CardInstance, ingredients: &[CardInstance]) -> Option<Vec<IngredientRecord>> {
    let own = kept.embiggened == Some(true);
    let records: Vec<IngredientRecord> = ingredients
        .iter()
        .map(|card| IngredientRecord {
            def_id: card.def_id.clone(),
            embiggened: card.embiggened == Some(true),
            parts: ingredients_of(card),
        })
        .collect();
    if records
        .iter()
        .all(|record| record.embiggened == own && record.parts.is_none())
    {
        None
    } else {
        Some(records)
    }
}

/// A text's flags and paid price (`texts_of`).
#[derive(Clone)]
pub struct TextFlags {
    pub flags: FlagsRef,
    pub embiggened: bool,
}

/// Each carried text's flags and paid price, one per recorded ingredient (R102); none if Vanilla (§6.3,
/// R115).
pub fn texts_of(state: &GameState, instance: &CardInstance) -> Vec<TextFlags> {
    if instance.vanilla || crate::alt_play::is_dormant(instance) {
        return Vec::new();
    }
    let Some(records) = ingredients_of(instance) else {
        return vec![TextFlags {
            flags: flags_of(state, instance),
            embiggened: instance.embiggened == Some(true),
        }];
    };
    fn walk(state: &GameState, radiant: bool, list: &[IngredientRecord]) -> Vec<TextFlags> {
        list.iter()
            .flat_map(|record| match record.parts.as_ref() {
                Some(parts) => walk(state, radiant, parts),
                None => {
                    vec![TextFlags {
                        flags: FlagsRef(face_ref(state, &record.def_id, radiant)),
                        embiggened: record.embiggened,
                    }]
                }
            })
            .collect()
    }
    walk(state, instance.radiant, &records)
}

#[cfg(test)]
mod tests {
    use super::*;

    const READ: &str = "test-read";
    const UNREAD: &str = "test-unread";

    fn read_card() -> CardScripts {
        let mut scripts = CardScripts::default();
        scripts.base.cry = Some(crate::script::hook(|_| Vec::new()));
        scripts
    }

    fn unread_card() -> CardScripts {
        panic!("a card nothing read was built")
    }

    #[test]
    fn r9647001_a_script_is_built_on_its_first_read_and_no_other_is() {
        let registry = Registry::new(&[(READ, read_card), (UNREAD, unread_card)]);
        let Place::At(read) = registry.table.place_of(READ) else {
            panic!("{READ} has a place");
        };
        assert_eq!(registry.table.place_of(UNREAD), Place::At(1));
        assert!(registry.map.values().all(|entry| entry.built.get().is_none()));

        let built = registry.at(read).expect("the read card is registered");
        assert!(built.scripts.base.cry.is_some());
        assert!(built.text.face(false).has(Feature::cry));
        assert!(!built.text.face(true).has(Feature::cry));

        let again = registry.get(READ).expect("the read card is registered");
        assert!(std::ptr::eq(again, &built.scripts), "built once");
        assert!(registry.map[UNREAD].built.get().is_none());
    }
}
