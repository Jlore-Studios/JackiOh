//! Battlegrounds: the eight-player auto-battler (docs/battlegrounds.md, whose sections the `BG…` tags name).
//!
//! Eight seats share one `BgState`. `bg_step` is its only way forward, pure as `run_reduce` is: a seat's action
//! (`BgAction`), or what only the host may do (`BgStep`: end a phase, hand a seat to a bot and back), each with a
//! salt of the host's (`BgEntry`). Nothing here reads a clock: a phase ends when the host says so. What each seat
//! may see is `bg_view`.
//!
//! `content` is the cards as data and the vocabulary of the shop rules, `rules` its one interpreter, `shop` the
//! pool, the shop and what a seat does in it, `lobby` the phases, pairing, damage and places, `offers` heroes and
//! augments, `record` what a placed seat leaves its host to keep, `fights` the bridge to `combat`, `view` what a
//! seat sees and `bot` the bots. `combat` is one round's fight between two boards, played by the engine alone
//! (`jackioh_engine::skirmish`). `puzzle` is one shop turn with a goal, its judge, its solver and its generator. `saved` is what a host asks of a state it kept from another build, and `call` all
//! of it as one call for a client that crosses by JSON.

pub mod bot;
pub mod call;
pub mod combat;
pub mod content;
mod fights;
mod glue;
mod grow;
mod lobby;
mod offers;
mod puzzle;
pub mod record;
mod rules;
mod saved;
mod shop;
mod view;

#[cfg(test)]
mod augment_tests;
#[cfg(test)]
mod backrow_tests;
#[cfg(test)]
mod bot_tests;
#[cfg(test)]
mod call_tests;
#[cfg(test)]
mod combat_tests;
#[cfg(test)]
mod content_tests;
#[cfg(test)]
mod flexible_tests;
#[cfg(test)]
mod glue_card_tests;
#[cfg(test)]
mod glue_tests;
#[cfg(test)]
mod hero_tests;
#[cfg(test)]
mod human_felinor_tests;
#[cfg(test)]
mod lobby_tests;
#[cfg(test)]
mod plagiarized_tribeless_tests;
#[cfg(test)]
mod puzzle_tests;
#[cfg(test)]
mod record_tests;
#[cfg(test)]
mod saved_tests;
#[cfg(test)]
mod scam_tests;
#[cfg(test)]
mod shop_tests;
#[cfg(test)]
mod testing;
#[cfg(test)]
mod tribe_tests;
#[cfg(test)]
mod view_tests;
#[cfg(test)]
mod walk_tests;
#[cfg(test)]
mod wording_tests;

use std::collections::BTreeMap;

use jackioh_engine::wire::{AttackHealth, Keyword};
use serde::{Deserialize, Serialize};

pub use bot::{bg_bot_action, bg_bot_lean, bg_bot_leaning, bg_bot_leaning_step, bg_bot_step};
pub use call::{BgAnswer, BgCall, bg_call};
use combat::{CombatInput, CombatResult, Warband, WarbandCast};
pub use content::{
    BG_TRIBES, BgAugment, BgAugmentCategory, BgAugmentTier, BgBackrow, BgBackrowKind, BgCondition, BgContent,
    BgDiscount, BgEffect, BgFilter, BgHero, BgKind, BgOnce, BgPassive, BgPick, BgPower, BgRule, BgSelect,
    BgSpell, BgTiers, BgTribe, BgTrigger, BgUnit, BgWho, bg_content,
};
pub use fights::bg_survivor_tiers;
pub use glue::{BgGain, BgGainTo};
pub use lobby::{bg_all_ready, bg_create, bg_fold, bg_step};
pub use offers::{bg_offer_of_tier, bg_offer_stands};
pub use puzzle::{
    BgGenerated, BgHallIdea, BgHallPuzzle, BgLessonKind, BgPuzzle, BgPuzzleCard, BgPuzzleFind, BgPuzzleGoal,
    BgPuzzleLesson, BgPuzzleOffer, BgPuzzlePosition, BgPuzzleProof, BgPuzzleRefused, BgPuzzleShop,
    BgPuzzleSide, BgPuzzleTable, BgPuzzleVerdict, BgPuzzleVersion, BgSolveAnswer, BgSolveBudget, BgSolveEnd,
    BgSolveReport, bg_hall_of_fame, bg_position_seeds, bg_puzzle_fight, bg_puzzle_generate, bg_puzzle_judge,
    bg_puzzle_seeds, bg_puzzle_solve, bg_puzzle_table, bg_puzzle_told, bg_puzzle_turn, bg_puzzle_version,
};
pub use record::{BgCardCount, BgSeatRecord, BgStatKind, bg_record};
pub use saved::{bg_content_version, bg_knows, bg_resumes};
pub use shop::bg_pool_fault;
pub use view::{
    BgCardView, BgConstants, BgFightView, BgFindView, BgFinish, BgFinishCard, BgOfferView, BgOwnView,
    BgRivalView, BgShopView, BgView, BgWatchTurn, bg_constants, bg_living, bg_shop_seconds, bg_view,
    bg_watched,
};

/// One seat as the host deals it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BgSeatSetup {
    pub name: String,
    /// A bot's strength, 1 to `BG_BOT_NOISE`'s length; absent for a person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub bot: Option<usize>,
    /// R9258002: whether the table is told a bot was dealt this seat. A custom lobby's alone: never a ranked one's (BG1).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub says_bot: bool,
}

/// BG13: how long a lobby's shops last, against the usual time (R9258001).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum BgPace {
    Slow,
    #[default]
    Normal,
    Fast,
}

impl BgPace {
    fn is_normal(&self) -> bool {
        *self == BgPace::Normal
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BgSetup {
    pub seed: String,
    pub seats: Vec<BgSeatSetup>,
    #[serde(default, skip_serializing_if = "BgPace::is_normal")]
    #[cfg_attr(feature = "ts", ts(as = "Option<BgPace>", optional))]
    pub pace: BgPace,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum BgPhase {
    /// Everyone picks a hero.
    #[default]
    Hero,
    Shop,
    /// The round's fights are made and being watched; their damage lands as the phase ends.
    Combat,
    Over,
}

// What a host saves (`BgState` and all of it) reads a field another build did not write as its default, so a lobby
// outlives a deploy. A type here whose every value means something has no default: a field it gains needs its own.

/// R9253004: the Unit a Carnivorous Cube ate, as it remembers it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", default)]
pub struct BgMeal {
    /// Its entry's id.
    pub id: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub radiant: bool,
}

/// A card anywhere in a lobby: in a shop, a find, a hand, on a board.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", default)]
pub struct BgCard {
    /// Its seat's own number for it.
    pub uid: u32,
    /// Its content entry's id.
    pub id: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub radiant: bool,
    /// Summoned in the shop: it holds no copy of the pool's and sells for 1 (R9941000).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub created: bool,
    /// The copies it holds out of the pool, given back when it leaves the game.
    #[serde(skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<i32>", optional))]
    pub copies: i32,
    /// Attack and Health gained for good.
    #[serde(skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<i32>", optional))]
    pub attack: i32,
    #[serde(skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<i32>", optional))]
    pub health: i32,
    /// Keywords gained for good.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Keyword>>", optional))]
    pub keywords: Vec<Keyword>,
    /// Rounds it still sits out.
    #[serde(skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<i32>", optional))]
    pub dormant: i32,
    /// A fused copy's reward: the tier of the find that playing it gives.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub find_tier: Option<i32>,
    /// Unknown to its own player too (`BgEffect::ArmTrap`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub hidden: bool,
    /// It died in the last combat.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub died: bool,
    /// It attacked in the last combat.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub attacked: bool,
    /// How often each counted rule of it has come up, by the rule's index.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<BTreeMap<usize, i32>>", optional))]
    pub counts: BTreeMap<usize, i32>,
    /// `BgEffect::Remember`'s numbers.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<BTreeMap<String, i32>>", optional))]
    pub memory: BTreeMap<String, i32>,
    /// The cards it was Equipped with (R9252000).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<BgWorn>>", optional))]
    pub worn: Vec<BgWorn>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub eaten: Option<BgMeal>,
    /// The entry id of the tavern spell it brings when it dies (`BgEffect::Will`).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub will: Option<String>,
    /// A shop's Unit kept for the next shop, and what it will cost less there (`BgEffect::Keep`).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub kept: Option<i32>,
    /// What it costs less in this shop.
    #[serde(skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<i32>", optional))]
    pub less: i32,
    /// Its text is gone (R9255002).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub vanilla: bool,
}

/// A card that joined a Unit for good: its stats and keywords are the Unit's own by now.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", default)]
pub struct BgWorn {
    pub id: String,
    pub radiant: bool,
    /// As `BgCard::copies`.
    pub copies: i32,
}

/// BG3. `units` keeps no gap: a bought card's place closes up.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", default)]
pub struct BgShop {
    pub units: Vec<BgCard>,
    pub spell: Option<BgCard>,
    pub backrow: Option<BgCard>,
    pub frozen: bool,
}

/// Where a find's pick goes, and what becomes of the rest (R9255004).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum BgFindTo {
    /// To the hand; the rest leave.
    #[default]
    Hand,
    /// To the hand; the rest go back to the shop, which they are of.
    Shop,
    /// It is cast at once; the rest are gone.
    Cast,
}

impl BgFindTo {
    fn is_hand(&self) -> bool {
        *self == BgFindTo::Hand
    }
}

/// One pick still to make: 1 of `options`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", default)]
pub struct BgFind {
    pub options: Vec<BgCard>,
    #[serde(skip_serializing_if = "BgFindTo::is_hand")]
    #[cfg_attr(feature = "ts", ts(as = "Option<BgFindTo>", optional))]
    pub to: BgFindTo,
}

/// BG8: the augments a seat picks 1 of, by id, each to be swapped once.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", default)]
pub struct BgOffer {
    pub options: Vec<String>,
    pub swapped: Vec<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", default)]
pub struct BgHeld {
    pub id: String,
    pub counts: BTreeMap<usize, i32>,
}

/// `BgEffect::Standing`, held by a seat.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BgStanding {
    pub tribe: BgTribe,
    /// More tribes that have it: a Unit of several has it once (R9965005).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<BgTribe>>", optional))]
    pub also: Vec<BgTribe>,
    pub attack: i32,
    pub health: i32,
}

/// `BgEffect::Later`, held by a seat until its round starts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", default)]
pub struct BgLater {
    pub round: i32,
    pub effects: Vec<BgEffect>,
}

/// What a seat did this shop, for the prices and effects that count it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", default)]
pub struct BgShopCounts {
    pub units_bought: i32,
    pub traps_bought: i32,
    pub units_sold: i32,
    pub played: i32,
    /// Refreshes made, and those still to come for nothing.
    pub refreshes: i32,
    pub free_refreshes: i32,
    /// Its accepted actions.
    pub actions: i32,
    /// Whether its own person did anything, a Ready too, with no bot in the seat (R9259002).
    pub by_person: bool,
}

/// How often one card, hero or augment came up for a seat's person this game (R9259001).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", default)]
pub struct BgSeen {
    #[serde(skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<i32>", optional))]
    pub offers: i32,
    /// Bought or picked, never by the clock.
    #[serde(skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<i32>", optional))]
    pub picks: i32,
    /// A tavern spell cast or a backrow card set at least once, wherever it came from.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub played: bool,
}

/// A seat's opponent: another seat, or with `ghost` a copy of that seat's warband, which takes no damage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", default)]
pub struct BgFoe {
    pub seat: usize,
    pub ghost: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum BgOutcome {
    Won,
    Lost,
    #[default]
    Tied,
}

/// One combat as a seat lived it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", default)]
pub struct BgResult {
    pub round: i32,
    pub foe: BgFoe,
    pub outcome: BgOutcome,
    /// What the loser took, or would have as a ghost.
    pub damage: i32,
}

/// A warband as it fought, and what its damage reads.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", default)]
pub struct BgFielded {
    pub warband: Warband,
    pub tier: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", default)]
pub struct BgSeat {
    pub name: String,
    pub bot: Option<usize>,
    /// R9258002: dealt to a bot that everyone is told is one.
    pub says_bot: bool,
    pub hero_offer: Vec<String>,
    pub hero: Option<String>,
    pub health: i32,
    pub armor: i32,
    pub gold: i32,
    /// What the next round's gold is changed by.
    pub next_gold: i32,
    pub tier: i32,
    /// What the rounds waited take off the next tier.
    pub tier_up_less: i32,
    pub shop: BgShop,
    /// The first and last round without a shop (`BgEffect::CloseShop`); 0 for none.
    pub closed_from: i32,
    pub closed_until: i32,
    pub hand: Vec<BgCard>,
    /// By lane, `BG_LANES` of each.
    pub board: Vec<Option<BgCard>>,
    pub backrow: Vec<Option<BgCard>>,
    pub finds: Vec<BgFind>,
    pub offer: Option<BgOffer>,
    pub augments: Vec<BgHeld>,
    /// Every augment shown, in order, each time it was (R9249008).
    pub seen_augments: Vec<String>,
    pub standing: Vec<BgStanding>,
    /// What its Starship has for good (R9965002).
    #[serde(skip_serializing_if = "glue::is_nothing")]
    #[cfg_attr(feature = "ts", ts(as = "Option<AttackHealth>", optional))]
    pub starship: AttackHealth,
    pub later: Vec<BgLater>,
    pub next_combat: Vec<BgEffect>,
    pub backrow_less: i32,
    /// The hero power: its rules' counts, its uses and the first round it may be used again.
    pub power_counts: BTreeMap<usize, i32>,
    pub power_uses: i32,
    pub power_round: i32,
    /// Letters collected (`BgEffect::Letter`).
    pub letters: String,
    pub counts: BgShopCounts,
    /// Tavern spells cast from hand this game (R9253005).
    pub spells_cast: i32,
    /// The last uid given to a card of its own, a count no other seat can read anything from.
    pub next_uid: u32,
    pub ready: bool,
    /// Combats won in a row, or lost if negative.
    pub streak: i32,
    pub results: Vec<BgResult>,
    /// The Units its last opponent fielded, by entry id.
    pub foe_units: Vec<String>,
    /// The tribe it fielded most of in its last combat.
    pub tribe: Option<BgTribe>,
    /// Its warband as it last fought: its ghost, once it is out.
    pub fielded: Option<BgFielded>,
    /// Set as it goes out, or wins.
    pub place: Option<i32>,
    /// The uids of the Units it fielded that died in its last combat, the first to fall first.
    pub fallen: Vec<u32>,
    /// The Spells its warband opens with (`BgEffect::Opening`): written only on the copy a warband is built from.
    pub opening: Vec<WarbandCast>,
    /// The rounds whose shop its own person took an action in (R9259002).
    pub rounds: i32,
    /// What its own person was offered and took, no bot, by entry id (R9259001).
    pub seen: BTreeMap<String, BgSeen>,
}

/// One of a round's pairs. With `ghost`, `b` is only copied: it plays, takes and scores nothing here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", default)]
pub struct BgPair {
    pub a: usize,
    pub b: usize,
    pub ghost: bool,
}

/// What a won fight's damage is made of (R9261001).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", default)]
pub struct BgDamageParts {
    /// The winner's tavern tier.
    pub tier: i32,
    /// The tier each of the winner's survivors counts as, in the result's order.
    pub survivors: Vec<i32>,
    /// The most the round lets through, where that is less than the tiers together.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub cap: Option<i32>,
    /// What the loser is left with, absent for a ghost, which loses nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub left: Option<BgHeroLeft>,
}

/// A hero's Armor and Health once a fight's damage has landed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", default)]
pub struct BgHeroLeft {
    pub armor: i32,
    pub health: i32,
}

/// One fight of the round: `a` is the combat's p1, `b` its p2.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BgFight {
    pub pair: BgPair,
    pub input: CombatInput,
    pub result: CombatResult,
    /// What the loser takes.
    pub damage: i32,
    /// What `damage` is made of; absent for a tie.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub parts: Option<BgDamageParts>,
    /// The places whose Unit died, by side, numbered as `BgAction::Play`'s; one that came back by Reborn died too.
    pub fell: [Vec<i32>; 2],
    /// The places whose Unit attacked, by side.
    #[serde(default)]
    pub attacked: [Vec<i32>; 2],
    /// Units that died, by side, the summoned ones too.
    pub deaths: [i32; 2],
    /// What each side keeps of it (R9965000).
    #[serde(default, skip_serializing_if = "glue::none_gained")]
    #[cfg_attr(feature = "ts", ts(as = "Option<[Vec<BgGain>; 2]>", optional))]
    pub gains: [Vec<BgGain>; 2],
    /// Why the engine could not play it, which makes it a tie: a fault in the content, for the host to log.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub refused: Option<String>,
}

/// A whole lobby: with its content, everything the next step reads.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", default)]
pub struct BgState {
    pub seed: String,
    /// Log entries folded so far; with an entry's salt it names what that entry draws from (`rules::Stream`).
    pub steps: u32,
    /// 0 while heroes are picked.
    pub round: i32,
    pub phase: BgPhase,
    pub pace: BgPace,
    pub seats: Vec<BgSeat>,
    /// Copies left of each Unit, by entry id (BG3).
    pub pool: BTreeMap<String, i32>,
    /// The lobby's tier for each of `BG_AUGMENT_ROUNDS`.
    pub augment_tiers: [BgAugmentTier; 3],
    /// The seats in the order the round robin runs through (BG10).
    pub order: Vec<usize>,
    /// The round's pairs, drawn as it starts so the shop can show them.
    pub pairs: Vec<BgPair>,
    /// The round's fights, from the shop's close until their damage lands.
    pub fights: Vec<BgFight>,
}

/// What a seat may do. Each names what it acts on, so one that comes late or twice is refused rather than taken for
/// another.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum BgAction {
    PickHero {
        id: String,
    },
    /// Any card of the shop, to the hand.
    Buy {
        uid: u32,
    },
    /// A Unit from hand onto an empty lane, a backrow card onto an open slot (over the one there, which is lost)
    /// or a tavern spell. Lanes are 1 to `BG_LANES`; for a Unit, the backrow slots go on from there (R9948000).
    Play {
        uid: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        lane: Option<i32>,
        /// The Unit its rule names.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        target: Option<u32>,
    },
    Sell {
        uid: u32,
    },
    /// To a lane, changing places with the card there. A Unit's are numbered as `Play`'s.
    Move {
        uid: u32,
        lane: i32,
    },
    /// Deals a new shop on that round.
    Refresh {
        round: i32,
    },
    /// Keeps the shop for the next round, or lets it go again.
    Freeze {
        on: bool,
    },
    /// To that tavern tier, the next one.
    TierUp {
        tier: i32,
    },
    HeroPower {
        round: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        target: Option<u32>,
    },
    PickAugment {
        id: String,
    },
    SwapAugment {
        id: String,
    },
    /// An option of the first find.
    PickFind {
        uid: u32,
    },
    /// Done with that phase of that round. Any later action in it takes it back.
    Ready {
        round: i32,
        phase: BgPhase,
    },
    Concede,
}

/// One step of a lobby.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum BgStep {
    Act {
        seat: usize,
        action: BgAction,
    },
    /// The host's: the phase's time is up, or everyone is ready.
    EndPhase,
    /// The host's: a bot of that strength plays the seat from now on, or its person does again. Either is to be
    /// Ready for itself (R9256001).
    Seat {
        seat: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        bot: Option<usize>,
    },
}

/// One entry of a lobby's log. The salt is the host's, new and random for each entry and shown to nobody: what the
/// entry draws depends on it, so nothing a player has seen lets them work out what comes next.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BgEntry {
    pub salt: String,
    pub step: BgStep,
}

/// A lobby as one file: its setup and its log, which fold to its state (`bg_fold`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BgFile {
    pub setup: BgSetup,
    pub steps: Vec<BgEntry>,
}

impl BgSeat {
    pub fn alive(&self) -> bool {
        self.place.is_none()
    }

    /// Whether `BgEffect::CloseShop` takes its shop on `round`.
    pub fn is_closed(&self, round: i32) -> bool {
        self.closed_from > 0 && (self.closed_from..=self.closed_until).contains(&round)
    }

    /// Its Armor and Health after `damage`, which Armor takes first.
    fn after(&self, damage: i32) -> BgHeroLeft {
        let blocked = self.armor.min(damage);
        BgHeroLeft {
            armor: self.armor - blocked,
            health: self.health - (damage - blocked),
        }
    }

    /// Every card it holds, wherever it is.
    pub fn cards(&self) -> impl Iterator<Item = &BgCard> {
        self.shop
            .units
            .iter()
            .chain(&self.shop.spell)
            .chain(&self.shop.backrow)
            .chain(&self.hand)
            .chain(self.board.iter().flatten())
            .chain(self.backrow.iter().flatten())
            .chain(self.finds.iter().flat_map(|find| &find.options))
    }
}

fn is_zero(n: &i32) -> bool {
    *n == 0
}
