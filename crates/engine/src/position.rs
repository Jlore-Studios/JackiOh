//! R8352000: a position, the recipe a `GameState` is built from without playing to it (§17.1). Puzzles build
//! through `build_position`, which refuses a bad one with a reason; the testkit's scenarios through
//! `build_with`, without the puzzle's bounds.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::{DECK_SIZE, HAND_CAP, PUZZLE_HEALTH_MAX, PUZZLE_MANA_MAX, TURN_CAP_PLAYER_TURNS};
use crate::own_library::show_to_owner;
use crate::rng::Rng;
use crate::script::EngineSink;
use crate::state::{
    CardInstance, CreateGameOptions, GameState, LastBoardInput, create_game, find_instance_mut, new_instance,
};
use crate::wire::{
    AttackHealth, CardDef, CardType, Counters, GameEvent, Keyword, PLAYER_IDS, Phase, PlayerId, Position,
    Row, Tag, Zone, opponent_of,
};
use crate::zones::{
    BOTH_ROWS, LibraryPosition, MoveResult, MoveToZoneOptions, OffFieldZone, PlaceOnFieldOptions, ZoneSlot,
    row_size,
};

/// A setup entry's card: `def` or `defId`, aliases (`testkit::scenario`'s header).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct DefRef {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub def: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub def_id: Option<String>,
}

/// R78: cost layers persist in every zone, so setups seed them anywhere (R65, R66).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CostSetup {
    /// R65: added to the printed cost (§2.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub cost_mod: Option<i32>,
    /// R65: replaces the printed cost; modifiers still apply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub cost_override: Option<i32>,
}

/// An off-field entry's object form.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PileEntry {
    #[serde(flatten)]
    pub card: DefRef,
    #[serde(flatten)]
    pub cost: CostSetup,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub radiant: Option<bool>,
    /// MD-B6, R943: opts into Created (setup deals by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub created: Option<bool>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(untagged)]
pub enum PileSetup {
    Name(String),
    Entry(PileEntry),
}

/// A `field` or `backrow` entry.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct FieldEntry {
    #[serde(flatten)]
    pub card: DefRef,
    #[serde(flatten)]
    pub cost: CostSetup,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub radiant: Option<bool>,
    /// Overrides the type's row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub row: Option<Row>,
    /// 1-based lane; omitted, the row's leftmost free zone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub lane: Option<i32>,
    /// §3.2 Stack, either row (B5 E21): buries the card already in its lane, which comes earlier in the list
    /// (or shares its `lane`); the pile reads top-first, the list's reverse.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub stack: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub position: Option<Position>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub damage: Option<i32>,
    /// §10.1 counters: #91's plague and #93's grade.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub counters: Option<Counters>,
    /// A public backrow card (§10.8, R33); `false` stays `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub face_up: Option<bool>,
    /// §10.4 layer 1 / R41: a token summoned X/X.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub stats_override: Option<AttackHealth>,
    /// MD-B6, R943: as on `PileEntry`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub created: Option<bool>,
    /// R1839000: Dormant with this countdown (`{ "turns": 2 }`, `{}` for none); not arriving, its text starts
    /// nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub slumber: Option<crate::state::Slumber>,
    /// R8352000: a unit that entered this turn, so summoning sick (§4.1); omitted, it is ready.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub sick: Option<bool>,
    /// R8352000: a unit that has attacked this turn (its exertion spent); omitted, it has not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub attacked: Option<bool>,
    /// `CardInstance.buffs`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub buffs: Option<AttackHealth>,
    /// `CardInstance.granted_keywords`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Keyword>>", optional))]
    pub granted_keywords: Vec<Keyword>,
    /// `CardInstance.granted_tags`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Tag>>", optional))]
    pub granted_tags: Vec<Tag>,
    /// `CardInstance.memory`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "Record<string, unknown>"))]
    pub memory: Option<Box<IndexMap<String, Value>>>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(untagged)]
pub enum FieldSetup {
    Name(String),
    Entry(FieldEntry),
}

pub type BackrowSetup = FieldSetup;

/// A key it does not read is refused by name (#6446).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SideSetup {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hand: Option<Vec<PileSetup>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub field: Option<Vec<FieldSetup>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub backrow: Option<Vec<BackrowSetup>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub library: Option<Vec<PileSetup>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub graveyard: Option<Vec<PileSetup>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub exile: Option<Vec<PileSetup>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub health: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub mana: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub armor: Option<i32>,
    /// R9983000: the lanes whose unit zone starts Locked (§3.2), a card standing in one or not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub locked_units: Option<Vec<i32>>,
    /// R9983000: `locked_units` for the backrow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub locked_backrow: Option<Vec<i32>>,
}

/// R8352000: a whole position (§17.1).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GamePosition {
    pub seed: String,
    /// Omitted, the cursor the build reached.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub rng_cursor: Option<u32>,
    pub turn: i32,
    pub active: PlayerId,
    #[serde(default)]
    pub p1: SideSetup,
    #[serde(default)]
    pub p2: SideSetup,
}

impl GamePosition {
    pub fn side(&self, player: PlayerId) -> &SideSetup {
        match player {
            PlayerId::P1 => &self.p1,
            PlayerId::P2 => &self.p2,
        }
    }
}

/// A scenario's other `create_game` inputs.
#[derive(Clone, Debug, Default)]
pub(crate) struct BuildExtras {
    pub last_boards: Option<LastBoardInput>,
    pub glitch_boards: Option<LastBoardInput>,
    pub win_rates: Option<crate::win_rates::WinRateTable>,
    /// R9251000: set before the first card is placed, so the board settles by it.
    pub skirmish: Option<crate::skirmish::Skirmish>,
}

/// R8352000: `position` built, or why it is refused.
pub fn build_position(position: &GamePosition) -> Result<GameState, String> {
    check_bounds(position)?;
    build_with(position, &BuildExtras::default())
}

/// R8352000: the puzzle's bounds; zones are checked as placed.
pub fn check_bounds(position: &GamePosition) -> Result<(), String> {
    if position.turn < 1 || position.turn >= TURN_CAP_PLAYER_TURNS {
        return Err(format!(
            "position: turn {} is outside 1 to {}, as the turn cap is {TURN_CAP_PLAYER_TURNS}",
            position.turn,
            TURN_CAP_PLAYER_TURNS - 1
        ));
    }
    for player in PLAYER_IDS {
        let seat = player.as_str();
        let side = position.side(player);
        let in_hand = side.hand.as_ref().map_or(0, Vec::len);
        if in_hand > HAND_CAP.max(0) as usize {
            return Err(format!(
                "position: {seat}.hand holds {in_hand} cards, more than HAND_CAP ({HAND_CAP})"
            ));
        }
        if let Some(health) = side.health
            && !(1..=PUZZLE_HEALTH_MAX).contains(&health)
        {
            return Err(format!(
                "position: {seat}.health {health} is outside 1 to {PUZZLE_HEALTH_MAX}"
            ));
        }
        if let Some(mana) = side.mana
            && !(0..=PUZZLE_MANA_MAX).contains(&mana)
        {
            return Err(format!(
                "position: {seat}.mana {mana} is outside 0 to {PUZZLE_MANA_MAX}"
            ));
        }
        if let Some(armor) = side.armor
            && armor < 0
        {
            return Err(format!("position: {seat}.armor {armor} is below 0"));
        }
        for slot in locks_of(player, side) {
            if !(1..=row_size(slot.row)).contains(&slot.lane) {
                return Err(format!(
                    "position: {seat} has no {} zone {} to lock",
                    slot.row.as_str(),
                    slot.lane
                ));
            }
        }
    }
    Ok(())
}

/// R9983000.
fn locks_of(player: PlayerId, side: &SideSetup) -> impl Iterator<Item = ZoneSlot> + '_ {
    [
        (Row::Units, &side.locked_units),
        (Row::Backrow, &side.locked_backrow),
    ]
    .into_iter()
    .flat_map(move |(row, lanes)| {
        lanes.iter().flatten().map(move |lane| ZoneSlot {
            player,
            row,
            lane: *lane,
        })
    })
}

// Card references

/// Plus transient (Fuse) defs.
fn visible_defs(state: &GameState) -> Vec<&CardDef> {
    crate::catalog::registered_catalog()
        .values()
        .chain(state.transient_defs.values())
        .collect()
}

#[cfg(feature = "testkit")]
fn stand_in_ids(state: &GameState, text: &str) -> Option<Vec<String>> {
    crate::testkit::stand_in::is_stand_in(text).then(|| {
        crate::catalog::find_def(Some(state), text)
            .map(|def| vec![def.id.clone()])
            .unwrap_or_default()
    })
}

#[cfg(not(feature = "testkit"))]
fn stand_in_ids(_state: &GameState, _text: &str) -> Option<Vec<String>> {
    None
}

/// The defIds matching at the first resolution step that matches (`testkit::scenario`'s header). R9249053: a
/// name means the card itself, never the Battlegrounds rewrite that shares it; its id names that one.
pub(crate) fn def_ids_for(state: &GameState, text: &str) -> Vec<String> {
    if let Some(ids) = stand_in_ids(state, text) {
        return ids;
    }
    let defs = visible_defs(state);
    let lower = text.to_lowercase();
    let steps: [&dyn Fn(&CardDef) -> bool; 4] = [
        &|def: &CardDef| def.id == text,
        &|def: &CardDef| def.index == text,
        &|def: &CardDef| def.look_of.is_none() && def.name == text,
        &|def: &CardDef| def.look_of.is_none() && def.name.to_lowercase() == lower,
    ];
    for step in steps {
        let hit: Vec<String> = defs
            .iter()
            .filter(|&&def| step(def))
            .map(|def| def.id.clone())
            .collect();
        if !hit.is_empty() {
            return hit;
        }
    }
    Vec::new()
}

// Setup

/// `create_game` validates decks (§2.6): the filler is `query`'s first DECK_SIZE ids in §5 order (R674's
/// Glitch in no pool), then emptied, `nextId` reset so ids start at `c1`.
fn filler_deck() -> Result<Vec<String>, String> {
    // Unshifted (#3117), or a rotated pool would drop a card and double another in the AI's decks.
    #[cfg(feature = "pool-probe")]
    let _unshifted = crate::testkit::pool_probe::hold_pool_shift(0);
    let defs: Vec<&CardDef> = crate::catalog::query(&crate::catalog::CatalogQueryArgs::default());
    let size = DECK_SIZE.max(0) as usize;
    if defs.len() < size {
        return Err(format!(
            "the registered catalog holds only {} non-token cards; create_game needs {DECK_SIZE} for its \
             filler deck (did jackioh_cards::register_all() run?)",
            defs.len()
        ));
    }
    Ok(defs.into_iter().take(size).map(|def| def.id.clone()).collect())
}

pub(crate) fn def_of(state: &GameState, def_id: &str) -> Result<CardDef, String> {
    crate::catalog::find_def(Some(state), def_id)
        .cloned()
        .ok_or_else(|| format!("unknown defId \"{def_id}\": register the catalog first"))
}

fn setup_def_id(state: &GameState, text: &str, label: &str) -> Result<String, String> {
    match def_ids_for(state, text).into_iter().next() {
        Some(first) => Ok(first),
        None => Err(format!(
            "{label}: no catalog card matches \"{text}\" — use a catalog id (\"core-043\"), a SPEC §5 index \
             (\"43\", \"T-rush\") or a name (\"Big Felinor\")"
        )),
    }
}

enum EntryRef<'a> {
    Name(&'a str),
    Fields(&'a DefRef),
}

/// One name from `def`/`defId`/a bare string; differing keys are a typo worth naming.
fn ref_of(entry: EntryRef<'_>, label: &str) -> Result<String, String> {
    let fields = match entry {
        EntryRef::Name(name) => return Ok(name.to_string()),
        EntryRef::Fields(fields) => fields,
    };
    if let (Some(def), Some(def_id)) = (&fields.def, &fields.def_id)
        && def != def_id
    {
        return Err(format!(
            "{label}: `def` is \"{def}\" but `defId` is \"{def_id}\"; they are aliases, so give one"
        ));
    }
    match fields.def.as_ref().or(fields.def_id.as_ref()) {
        Some(reference) => Ok(reference.clone()),
        None => Err(format!(
            "{label}: no card named — an entry needs `def` or `defId` (or be a plain string)"
        )),
    }
}

fn pile_ref(entry: &PileSetup) -> EntryRef<'_> {
    match entry {
        PileSetup::Name(name) => EntryRef::Name(name),
        PileSetup::Entry(fields) => EntryRef::Fields(&fields.card),
    }
}

fn field_ref(entry: &FieldSetup) -> EntryRef<'_> {
    match entry {
        FieldSetup::Name(name) => EntryRef::Name(name),
        FieldSetup::Entry(fields) => EntryRef::Fields(&fields.card),
    }
}

#[derive(Clone, Debug)]
struct Placement {
    entry: FieldEntry,
    def_id: String,
    row: Row,
    label: String,
    lane: Option<i32>,
}

/// §3.2: the type picks the row, `row` overrides; `field` and `backrow` take the same entries.
fn normalize_placement(
    state: &GameState,
    entry: &FieldSetup,
    fallback: Row,
    label: &str,
) -> Result<Placement, String> {
    let fields: FieldEntry = match entry {
        FieldSetup::Name(name) => FieldEntry {
            card: DefRef {
                def: Some(name.clone()),
                def_id: None,
            },
            ..FieldEntry::default()
        },
        FieldSetup::Entry(fields) => fields.clone(),
    };
    let def_id = setup_def_id(state, &ref_of(field_ref(entry), label)?, label)?;
    let def = def_of(state, &def_id)?;
    let implied = if def.type_ == CardType::Unit {
        Row::Units
    } else {
        Row::Backrow
    };
    let row = fields.row.unwrap_or(if def.type_ == CardType::Spell {
        fallback
    } else {
        implied
    });

    if def.type_ == CardType::Spell {
        return Err(format!(
            "{label}: \"{}\" is a Spell; a Spell is never on the field (§3.2)",
            def.name
        ));
    }
    // R3543000: a Flexible Unit may stand in the backrow; R10014000: a Flexible Field Spell may lie on a unit
    // zone, which no other card but a Unit takes.
    let lies = def.type_ == CardType::FieldSpell && crate::layers::prints_flexible_itself(&def);
    if row == Row::Units && def.type_ != CardType::Unit && !lies {
        return Err(format!(
            "{label}: \"{}\" is a {}; the unit zones hold Units only",
            def.name,
            def.type_.as_str()
        ));
    }
    let given = |keyword: &Keyword| crate::layers::grants_flexible(keyword.kind());
    let stands = crate::layers::prints_flexible(&def) || fields.granted_keywords.iter().any(given);
    if row == Row::Backrow && def.type_ == CardType::Unit && !stands {
        return Err(format!(
            "{label}: \"{}\" is a Unit; the backrow holds Field Spells and Traps",
            def.name
        ));
    }

    Ok(Placement {
        lane: fields.lane,
        entry: fields,
        def_id,
        row,
        label: label.to_string(),
    })
}

/// §3.2 lanes for a row's `(lane, stack)` entries: named lanes kept, others leftmost free; `stack: true` may
/// repeat a pinned `lane` or lands on the previous entry.
fn assign_lanes(entries: &[(Option<i32>, bool)], size: i32, label: &str) -> Result<Vec<i32>, String> {
    let mut taken: Vec<i32> = Vec::new();
    for (at, &(lane, stack)) in entries.iter().enumerate() {
        let Some(lane) = lane else {
            continue;
        };
        if lane < 1 || lane > size {
            return Err(format!(
                "{label}: lane {lane} is out of range; lanes are 1..{size}"
            ));
        }
        if taken.contains(&lane) && !stack {
            return Err(format!(
                "{label}: two cards were given lane {lane} — add `stack: true` to entry [{at}] for a §3.2 Stack pile"
            ));
        }
        if !taken.contains(&lane) {
            taken.push(lane);
        }
    }

    let mut lanes: Vec<i32> = Vec::new();
    let mut next = 1;
    for (at, &(lane, stack)) in entries.iter().enumerate() {
        if stack {
            let under = lane.or_else(|| at.checked_sub(1).and_then(|before| lanes.get(before).copied()));
            match under {
                Some(under) if lanes[..at].contains(&under) => {
                    lanes.push(under);
                    continue;
                }
                _ => {
                    let shown = under.map_or_else(|| "?".to_string(), |under| under.to_string());
                    return Err(format!(
                        "{label}: entry [{at}] has `stack: true` but lane {shown} holds nothing yet — the card \
                         it buries goes EARLIER in the list, the pile reading top-first"
                    ));
                }
            }
        }
        if let Some(lane) = lane {
            lanes.push(lane);
            continue;
        }
        while taken.contains(&next) {
            next += 1;
        }
        if next > size {
            return Err(format!(
                "{label}: the row holds {size} zones and the setup asks for more"
            ));
        }
        taken.push(next);
        lanes.push(next);
    }
    Ok(lanes)
}

/// R78: every setup entry may seed the cost layers.
fn apply_cost_setup(card: &mut CardInstance, cost: Option<&CostSetup>) {
    let Some(cost) = cost else {
        return;
    };
    if let Some(cost_mod) = cost.cost_mod {
        card.cost_mod = cost_mod;
    }
    if let Some(cost_override) = cost.cost_override {
        card.cost_override = Some(cost_override);
    }
}

/// Place one entry, in the ids' list order.
fn place_one(sink: &mut EngineSink<'_>, player: PlayerId, entry: &Placement) -> Result<(), String> {
    let row = entry.row;
    let turn = sink.state.turn;
    // `assign_lanes` set it.
    let lane = entry.lane.unwrap_or_default();
    let def = def_of(sink.state, &entry.def_id)?;

    let mut card = new_instance(
        &mut *sink.state,
        &entry.def_id,
        player,
        Zone::Field { player, row, lane },
    );
    if entry.entry.radiant == Some(true) {
        card.radiant = true;
    }
    // MD-B6, R943: dealt unless `created: true`.
    card.created = entry.entry.created.filter(|created| *created);
    if let Some(stats) = entry.entry.stats_override {
        card.stats_override = Some(stats);
    }
    if let Some(counters) = entry.entry.counters {
        card.counters = counters;
    }
    if let Some(buffs) = entry.entry.buffs {
        card.buffs = buffs;
    }
    card.granted_keywords.clone_from(&entry.entry.granted_keywords);
    if !entry.entry.granted_tags.is_empty() {
        card.granted_tags = Some(entry.entry.granted_tags.clone());
    }
    if let Some(memory) = &entry.entry.memory {
        card.memory.clone_from(memory.as_ref());
    }
    apply_cost_setup(&mut card, Some(&entry.entry.cost));
    // R3546000, R5865215: a GIGA or a wide Unit is placed at its size, as `place_with` does.
    let size = crate::giga::entry_size(&*sink.state, &card, row);
    card.giga = size.is_giga().then_some(true);
    card.wide = size.is_wide().then_some(true);
    let id = card.id.clone();

    // §3.2 Stack: `place_on_field` tops the lane.
    let slot = ZoneSlot { player, row, lane };
    let options = PlaceOnFieldOptions {
        stack: if entry.entry.stack == Some(true) {
            Some(true)
        } else {
            None
        },
    };
    // R1081000, R3543000: a Flexible Unit stands in the backrow, as if played there.
    let stands = row == Row::Backrow && crate::layers::is_flexible(&*sink.state, &card);
    let lies = row == Row::Units && crate::layers::is_flexible_field_spell(&*sink.state, &card);
    let placed = if stands {
        crate::zones::place_standing_on_field(&mut *sink.state, &mut card, slot, options)
    } else {
        crate::zones::place_on_field(&mut *sink.state, &mut card, slot, options)
    };
    if !placed {
        return Err(format!(
            "{}: {} {} lane {lane} would not take \"{}\"",
            entry.label,
            player.as_str(),
            row.as_str(),
            def.name
        ));
    }

    if let Some(card) = find_instance_mut(&mut *sink.state, &id) {
        if row == Row::Units && !lies {
            card.position = Some(entry.entry.position.unwrap_or(Position::Atk));
            if let Some(damage) = entry.entry.damage {
                card.damage = damage;
            }
        }
        if entry.entry.sick == Some(true) {
            card.summoned_turn = Some(turn);
        }
        if entry.entry.attacked == Some(true) {
            card.exertion.attacked = true;
        }
        // R33: as given, so a test can assert `faceUp: false`.
        if row == Row::Backrow
            && let Some(face_up) = entry.entry.face_up
        {
            card.face_up = Some(face_up);
        }
        if let Some(slumber) = entry.entry.slumber {
            card.slumber = Some(slumber);
        }
    }
    Ok(())
}

fn place_pile(
    sink: &mut EngineSink<'_>,
    player: PlayerId,
    zone: OffFieldZone,
    refs: &[PileSetup],
    label: &str,
) -> Result<(), String> {
    for (at, entry) in refs.iter().enumerate() {
        let at_ = format!("{label}[{at}]");
        let def_id = setup_def_id(sink.state, &ref_of(pile_ref(entry), &at_)?, &at_)?;
        let (radiant, cost, created) = match entry {
            PileSetup::Name(_) => (false, None, None),
            PileSetup::Entry(fields) => (
                fields.radiant == Some(true),
                Some(&fields.cost),
                fields.created.filter(|created| *created),
            ),
        };

        if zone == OffFieldZone::Hand {
            let _ = crate::setup::create_in_hand(&mut *sink, player, &def_id);
            // `create_in_hand` appends to the hand.
            if let Some(card) = sink.state.players[player].hand.last_mut() {
                if radiant {
                    card.radiant = true;
                }
                // MD-B6, R943: as above.
                card.created = created;
                apply_cost_setup(card, cost);
            }
            continue;
        }

        let mut card = new_instance(&mut *sink.state, &def_id, player, zone.zone_for(player));
        if radiant {
            card.radiant = true;
        }
        card.created = created;
        apply_cost_setup(&mut card, cost);
        let id = card.id.clone();
        // `position: "bottom"` keeps list order: `library[0]` is drawn next (draw.rs).
        let result = crate::zones::move_to_zone(
            &mut *sink.state,
            &mut card,
            zone,
            MoveToZoneOptions {
                position: Some(LibraryPosition::Bottom),
                ..MoveToZoneOptions::default()
            },
        );
        // R311: library cards are known and dealt on base faces, so Radiant here became so unseen (#28, #42).
        if zone == OffFieldZone::Library
            && result == MoveResult::Moved
            && let Some(card) = find_instance_mut(&mut *sink.state, &id)
        {
            show_to_owner(card);
            if let Some(known) = card.known_as.as_mut() {
                known.radiant = false;
            }
        }
        if result == MoveResult::Vanished {
            let name = def_of(sink.state, &def_id)?.name;
            return Err(format!(
                "{at_}: \"{name}\" is a unit token, and R11 makes one cease to exist on the way to a {}; put it \
                 in a hand or a library instead",
                zone.as_str()
            ));
        }
    }
    Ok(())
}

fn place_side(sink: &mut EngineSink<'_>, player: PlayerId, setup: &SideSetup) -> Result<(), String> {
    let seat = player.as_str();
    place_pile(
        sink,
        player,
        OffFieldZone::Hand,
        setup.hand.as_deref().unwrap_or(&[]),
        &format!("{seat}.hand"),
    )?;

    // `field` and `backrow` share lanes per row, `field` first.
    let mut placements: Vec<Placement> = Vec::new();
    for (at, entry) in setup.field.iter().flatten().enumerate() {
        placements.push(normalize_placement(
            sink.state,
            entry,
            Row::Units,
            &format!("{seat}.field[{at}]"),
        )?);
    }
    for (at, entry) in setup.backrow.iter().flatten().enumerate() {
        placements.push(normalize_placement(
            sink.state,
            entry,
            Row::Backrow,
            &format!("{seat}.backrow[{at}]"),
        )?);
    }
    for row in BOTH_ROWS {
        let in_row: Vec<usize> = (0..placements.len())
            .filter(|&at| placements[at].row == row)
            .collect();
        let entries: Vec<(Option<i32>, bool)> = in_row
            .iter()
            .map(|&at| (placements[at].lane, placements[at].entry.stack == Some(true)))
            .collect();
        let lanes = assign_lanes(&entries, row_size(row), &format!("{seat}.{}", row.as_str()))?;
        for (at, &index) in in_row.iter().enumerate() {
            placements[index].lane = lanes.get(at).copied();
        }
    }
    for entry in &placements {
        place_one(sink, player, entry)?;
    }

    place_pile(
        sink,
        player,
        OffFieldZone::Library,
        setup.library.as_deref().unwrap_or(&[]),
        &format!("{seat}.library"),
    )?;
    place_pile(
        sink,
        player,
        OffFieldZone::Graveyard,
        setup.graveyard.as_deref().unwrap_or(&[]),
        &format!("{seat}.graveyard"),
    )?;
    place_pile(
        sink,
        player,
        OffFieldZone::Exile,
        setup.exile.as_deref().unwrap_or(&[]),
        &format!("{seat}.exile"),
    )?;
    Ok(())
}

/// R8352000: `position` built, bounds unchecked. p1 then p2, hand → field → backrow → library → graveyard →
/// exile: ids depend on the position alone.
pub(crate) fn build_with(position: &GamePosition, extras: &BuildExtras) -> Result<GameState, String> {
    let deck = filler_deck()?;
    let mut state = create_game(&CreateGameOptions {
        seed: position.seed.clone(),
        decks: (deck.clone(), deck),
        last_boards: extras.last_boards.clone(),
        glitch_boards: extras.glitch_boards.clone(),
        win_rates: extras.win_rates.clone(),
        ..CreateGameOptions::default()
    });

    // Filler libraries only pass §2.6's validation.
    for player in PLAYER_IDS {
        let library = state.players[player].library.clone();
        for card in &library {
            crate::zones::remove_from_any_zone(&mut state, &mut card.clone());
        }
    }
    state.next_id = 1;
    state.skirmish = extras.skirmish.clone();

    let (active, turn) = (position.active, position.turn);
    state.active = active;
    state.turn = turn;
    state.phase = Phase::Main;
    state.players[active].turns_started = ((turn + 1) / 2).max(0);
    state.players[opponent_of(active)].turns_started = (turn / 2).max(0);

    let mut events: Vec<GameEvent> = Vec::new();
    let mut rng = Rng::new(&state.seed, state.rng_cursor);

    {
        let mut sink = EngineSink::new(&mut state, &mut events, &mut rng);
        for player in PLAYER_IDS {
            place_side(&mut sink, player, position.side(player))?;
        }
    }

    for player in PLAYER_IDS {
        let setup = position.side(player);
        let side = &mut state.players[player];
        crate::mana::refresh_mana(side);
        if let Some(mana) = setup.mana {
            side.mana.current = mana;
        }
        if let Some(health) = setup.health {
            side.hero.health = health;
        }
        if let Some(armor) = setup.armor {
            side.hero.armor = armor;
        }
        for slot in locks_of(player, setup) {
            crate::zones::lock_zone(&mut state, slot);
        }
    }

    // §4.5: one settle, so a unit placed at lethal damage dies.
    {
        let mut sink = EngineSink::new(&mut state, &mut events, &mut rng);
        crate::state_check::state_check(&mut sink);
    }
    state.rng_cursor = position.rng_cursor.unwrap_or_else(|| rng.cursor());
    Ok(state)
}
