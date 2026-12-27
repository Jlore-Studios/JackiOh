//! The Infinite Assault (`docs/infinite-assault.md` IA0 to IA6): a weekly 20-level gauntlet beside the
//! dungeon run, sharing its seeds, `Rng` use and fight report (CLAUDE.md rule 4). Its numbers are in
//! `crate::config` (rule 9), its content file is `src/assault.json`, and this file is the contract other
//! code relies on (`crates/run/README.md`).
//!
//! Every rule is the plan's (its IA sections); each decision it leaves open is a ruling note in issue
//! #4579's block ([[R4579000]], [[R4579001]], [[R4579002]]). The mode deals the week's Monday
//! ([[R9498000]]); a day below is the date a deal is dealt for.

mod attempt;
mod content;
mod day;

#[cfg(test)]
mod fight_tests;
#[cfg(test)]
mod invariants;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod walk_tests;

pub use attempt::{
    assault_create, assault_fight_report, assault_fight_setup, assault_fold, assault_record, assault_reduce,
};
pub use content::{assault_catalog_content, assault_placeholder_content};
pub(crate) use day::check_day;
pub use day::{assault_day, assault_day_seed, assault_week_start};

use jackioh_engine::config::Handicap;
use jackioh_engine::wire::{DeckMark, Rarity, SetName};
use serde::{Deserialize, Serialize};

use crate::config::{
    ASSAULT_COMMANDER_LEVELS, ASSAULT_HISTORY_WEEKS, ASSAULT_LEVELS, ASSAULT_RARITIES, ASSAULT_RARITY_CEILING,
};

/// What a day deals from: the set's cards by tag, and `assault.json`'s doctrines and Commanders.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AssaultContent {
    pub cards: Vec<AssaultCard>,
    pub doctrines: Vec<AssaultDoctrine>,
    pub commanders: Vec<AssaultCommander>,
}

/// One card the Assault may deal: an Infinite Assault card by set and tag ([[R4579001]]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AssaultCard {
    pub id: String,
    pub rarity: Rarity,
    pub doctrine: Option<String>,
    pub commander: bool,
}

/// One doctrine: an archetype of the set, a tag on its cards ([[R4579001]]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AssaultDoctrine {
    pub id: String,
    pub name: String,
    pub line: String,
    pub enemies: Vec<String>,
}

/// One Commander: a boss of one rank, its own cards on top of its doctrine ([[R4579001]]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AssaultCommander {
    pub id: String,
    pub name: String,
    pub rank: u8,
    pub doctrine: Option<String>,
    pub cards: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum AssaultUpgradeKind {
    OpeningCards,
    DeckSize,
    Radiant,
    Buffed,
    ManaBonus,
    ManaCap,
    HeroHealth,
    HeroArmor,
    ExtraDraw,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AssaultUpgrade {
    pub kind: AssaultUpgradeKind,
    pub stacks: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum AssaultEscalation {
    Cards,
    Upgrade { upgrade: AssaultUpgradeKind },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AssaultLevel {
    pub level: u8,
    pub enemy: String,
    pub doctrine: Option<String>,
    pub commander: Option<String>,
    /// What this level added: nothing on level 1, one escalation on a normal level, a card step and an
    /// upgrade on a Commander level.
    pub escalations: Vec<AssaultEscalation>,
    pub upgrades: Vec<AssaultUpgrade>,
    /// Its deck's Common, Rare, Epic, Legendary and Mythic counts: the level's slots ([[R4579000]]).
    pub rarities: [i32; ASSAULT_RARITIES],
    pub deck: Vec<String>,
    pub marks: Vec<DeckMark>,
    pub handicap: Handicap,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AssaultDay {
    pub date: String,
    pub seed: String,
    pub levels: Vec<AssaultLevel>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum AssaultDeckSource {
    Saved,
    Preset,
    DayDeck,
}

/// IA6: an attempt's setup: the day, the deck and its source, the start level, the attempt number
/// ([[R4579002]]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AssaultSetup {
    pub date: String,
    pub deck: Vec<String>,
    pub source: AssaultDeckSource,
    pub start_level: u8,
    pub attempt: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum AssaultPhase {
    Briefing,
    Fight,
    Lost,
    Repelled,
    Abandoned,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AssaultState {
    pub setup: AssaultSetup,
    pub level: u8,
    pub phase: AssaultPhase,
    pub beaten: Vec<u8>,
    pub turns: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum AssaultAction {
    Fight,
    FightOver { won: bool, turns: i32 },
    Abandon,
}

/// What the caller hands `createGame` for the fight being played: human P1, enemy P2 ([[R4579002]]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AssaultFightSetup {
    pub seed: String,
    pub human_deck: Vec<String>,
    pub human_handicap: Handicap,
    pub enemy_deck: Vec<String>,
    pub enemy_handicap: Handicap,
    pub enemy_marks: Vec<DeckMark>,
    /// R4595000: the sets the enemy's deck is dealt from, `createGame`'s `deckSets` at P2: the Assault's
    /// own, which the mode states openly.
    pub enemy_sets: Vec<SetName>,
    pub level: AssaultLevel,
}

/// IA6: the record of one deal's date, the week's Monday ([[R9498000]]): highest level beaten, checkpoints reached, attempts started and the attempt that
/// first repelled the Assault, if any ([[R4579002]]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AssaultRecord {
    pub date: String,
    pub best: u8,
    pub checkpoints: Vec<u8>,
    pub attempts: u32,
    pub repelled_on: Option<u32>,
}

/// IA6: an attempt as one file: its setup, the day's record at its start and the action log, with the
/// catalog version the caller folds under ([[R3496000]]), which nothing here reads ([[R4579002]]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AssaultFile {
    pub version: String,
    pub setup: AssaultSetup,
    pub record: AssaultRecord,
    pub actions: Vec<AssaultAction>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AssaultConstants {
    pub levels: u8,
    pub commander_levels: Vec<u8>,
    pub checkpoints: Vec<u8>,
    pub history_weeks: u32,
}

pub fn assault_constants() -> AssaultConstants {
    AssaultConstants {
        levels: ASSAULT_LEVELS,
        commander_levels: ASSAULT_COMMANDER_LEVELS.to_vec(),
        checkpoints: checkpoints(),
        history_weeks: ASSAULT_HISTORY_WEEKS,
    }
}

/// A rarity's position in the deck's slots, by name; a Token prints none and takes none ([[R4579001]]).
pub(crate) fn slot_of(rarity: Rarity) -> Option<usize> {
    jackioh_engine::wire::PrintedRarity::ALL
        .iter()
        .position(|printed| printed.as_str() == rarity.as_str())
}

/// IA2: the rarest slot a level may hold, as a slot index: the last `ASSAULT_RARITY_CEILING` row at or
/// below the level ([[R4579000]]).
pub(crate) fn ceiling_at(level: u8) -> usize {
    let mut ceiling = 1;
    for (from, rarity) in ASSAULT_RARITY_CEILING {
        if level >= from {
            ceiling = match rarity {
                jackioh_engine::wire::PrintedRarity::Common => 0,
                jackioh_engine::wire::PrintedRarity::Rare => 1,
                jackioh_engine::wire::PrintedRarity::Epic => 2,
                jackioh_engine::wire::PrintedRarity::Legendary => 3,
                jackioh_engine::wire::PrintedRarity::Mythic => 4,
            };
        }
    }
    ceiling
}

pub(crate) fn commander_rank(level: u8) -> Option<usize> {
    ASSAULT_COMMANDER_LEVELS.iter().position(|at| *at == level)
}

/// IA6: the levels an attempt may start at besides 1: each Commander level below the top, plus one
/// ([[R4579002]]).
pub(crate) fn checkpoints() -> Vec<u8> {
    ASSAULT_COMMANDER_LEVELS
        .iter()
        .filter(|at| **at < ASSAULT_LEVELS)
        .map(|at| at + 1)
        .collect()
}
