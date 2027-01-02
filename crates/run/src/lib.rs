//! `jackioh_run`: the dungeon run, a seeded map of fights and tiles strung around plain games, as the
//! engine's `duos` wraps two; no card or game rule knows about a run. `README.md` is this crate's
//! contract. The rules are spec §15 and, for the Infinite Assault (`assault`), §16, each tagged with its
//! plan section (`DR…`, `IA…`); every number is in `config.rs`. The caller passes the content in
//! (`RunContent`).
//!
//! Like the engine's `reduce`, `run_reduce` takes no rng: it rebuilds it from `(seed, rng_cursor)` and
//! writes the cursor back, so a run file (`RunFile`) folds to the same state anywhere, which is how a
//! Campaign run is checked before it pays (DR1).

pub mod assault;
pub mod battlegrounds;
pub mod config;
mod fight;
pub mod puzzle;

#[cfg(test)]
mod fight_tests;
#[cfg(test)]
mod invariants;
#[cfg(test)]
mod map_fuzz_tests;
#[cfg(test)]
mod map_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod walk_tests;

pub use assault::{
    AssaultAction, AssaultCard, AssaultCommander, AssaultConstants, AssaultContent, AssaultDay,
    AssaultDeckSource, AssaultDoctrine, AssaultEscalation, AssaultFightSetup, AssaultFile, AssaultLevel,
    AssaultPhase, AssaultRecord, AssaultSetup, AssaultState, AssaultUpgrade, AssaultUpgradeKind,
    assault_catalog_content, assault_constants, assault_create, assault_day, assault_day_seed,
    assault_fight_report, assault_fight_setup, assault_fold, assault_placeholder_content, assault_record,
    assault_reduce, assault_week_start,
};
pub use battlegrounds::{
    BgAction, BgConstants, BgContent, BgEntry, BgFight, BgFile, BgPace, BgPhase, BgSeatSetup, BgSetup,
    BgState, BgStep, BgView, bg_all_ready, bg_bot_action, bg_bot_step, bg_constants, bg_content, bg_create,
    bg_fold, bg_knows, bg_shop_seconds, bg_step, bg_view,
};
pub use fight::{RunFightSetup, run_catalog_content, run_fight_report, run_fight_setup};

use std::collections::BTreeSet;

use jackioh_engine::config::PERCENT;
use jackioh_engine::rng::Rng;
use jackioh_engine::wire::{CardType, PrintedRarity, SINGLE_PLAYER_SETS, SetName};
use serde::{Deserialize, Serialize};

use crate::config::{
    RUN_ACT_ROWS, RUN_ACT_TIERS, RUN_ACTS, RUN_ARTIFACT_LEVEL_MAX, RUN_ARTIFACT_PERCENT, RUN_ARTIFACT_PRICE,
    RUN_BUFF_TICKETS, RUN_CAMPFIRE_MAX_HP, RUN_CAMPFIRE_REMOVE, RUN_CARD_PRICE, RUN_CHEST_ARTIFACT_PERCENT,
    RUN_CHEST_COINS, RUN_CHEST_TICKETS, RUN_COINS, RUN_DECK_MAX, RUN_ELITE_PERCENT, RUN_ENEMY_DECK_SIZE,
    RUN_GHOST_PERCENT, RUN_KEEP, RUN_KEEP_MAX, RUN_LEVEL_EMBERS, RUN_LEVEL_TICKETS, RUN_MAP_COLUMNS,
    RUN_MAP_PATHS, RUN_MAX_HP, RUN_MINI_BOSS_DROP_TIER, RUN_PACK_SIZE, RUN_PRESET_DECKS, RUN_RADIANT_TICKETS,
    RUN_REMOVE_PRICE, RUN_REWARD_PACKS, RUN_ROUTE_FIGHTS_MAX, RUN_ROUTE_FIGHTS_MIN, RUN_ROUTE_TILES_MIN,
    RUN_SCORE_CARD_DRAWN, RUN_SCORE_CURSE_POINT_PERCENT, RUN_SCORE_DAMAGE, RUN_SCORE_FIGHT,
    RUN_SCORE_FINAL_BOSS_PERCENT, RUN_SCORE_HEALING, RUN_SCORE_MINI_BOSS_PERCENT, RUN_SCORE_PER_EMBER,
    RUN_SCORE_ROW, RUN_SEED_LENGTH, RUN_SHOP_ARTIFACTS, RUN_SHOP_CARDS, RUN_SHRINE_OFFERS, RUN_SLOT_COUNT,
    RUN_SLOT_LADDER, RUN_STARTER_ARTIFACT_POINTS, RUN_STARTER_ARTIFACTS_MAX, RUN_STARTER_SIZE, RUN_TICKETS,
    RUN_TIER_POINTS, RUN_TILE_WEIGHTS, RUN_WIN_MAX_HP,
};

/// What a run deals from: the designer's lists, or `run_placeholder_content` until they land.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RunContent {
    /// Every card a run may meet; a boss card (single-player set) only through its boss's deck.
    pub pool: Vec<RunPoolCard>,
    pub starter_access: Vec<String>,
    pub enemies: Vec<RunEnemyDef>,
    pub passives: Vec<RunPassiveDef>,
    pub events: Vec<RunEventDef>,
    pub curses: Vec<RunCurseDef>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RunPoolCard {
    pub id: String,
    pub name: String,
    pub rarity: PrintedRarity,
    pub set: SetName,
    pub card_type: CardType,
    #[serde(default)]
    pub tags: Vec<String>,
    /// R9069000: the base face is Immutable as the engine reads it, so no Buff changes the card on it.
    #[serde(default)]
    pub immutable: bool,
    /// R9069000: the same of the Radiant face.
    #[serde(default)]
    pub immutable_radiant: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RunEnemyDef {
    pub id: String,
    pub name: String,
    pub tier: RunNodeKind,
    #[serde(default)]
    pub deck: Vec<String>,
    /// The artifacts it carries into the fight, a boss's own (DR5); none changes the fight (R3586001).
    #[serde(default)]
    pub artifacts: Vec<String>,
    /// A boss's drop (DR6): the final boss's is its own Unobtainable artifact; a mini-boss without one drops
    /// a seeded random artifact of `RUN_MINI_BOSS_DROP_TIER` or better.
    #[serde(default)]
    pub drop: Option<String>,
}

/// DR3, DR5: what a passive is: Combat works in a fight, Economic on the map, Enemy is carried only by
/// enemies, a blessing is a shrine's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum RunPassiveKind {
    Combat,
    Economic,
    Enemy,
    Blessing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum RunTier {
    Bronze,
    Silver,
    Gold,
    Platinum,
    Diamond,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RunPassiveDef {
    pub id: String,
    pub name: String,
    pub kind: RunPassiveKind,
    pub text: String,
    #[serde(default)]
    pub tier: Option<RunTier>,
    /// What it does on the map. A Combat or Enemy artifact has none: a Combat one acts through its
    /// `fight_effect`, an Enemy one changes nothing (R3586001).
    #[serde(default)]
    pub effect: Option<RunEffect>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub fight_effect: Option<RunFightEffect>,
    #[serde(default)]
    pub starter: bool,
    /// DR5: only its boss gives it, nothing else deals it, and it cannot be extracted.
    #[serde(default)]
    pub unobtainable: bool,
    #[serde(default)]
    pub god: Option<String>,
}

/// A passive's effect on the map. An artifact's counts once per level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum RunEffect {
    /// Keep more cards from each pack, up to `RUN_KEEP_MAX`.
    KeepMore {
        n: i32,
    },
    Skip {
        coins: i32,
    },
    PackSize {
        n: i32,
    },
    ShopDiscount {
        percent: i32,
    },
    CoinsPerFight {
        n: i32,
    },
    TicketsPerFight {
        n: i32,
    },
    MaxHp {
        n: i32,
    },
}

/// R2922001: what a curse or Combat artifact does to a fight, as a change to one seat's handicap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum RunFightEffect {
    /// The enemy's hero starts with this much more health.
    EnemyHealth { n: i32 },
    /// The enemy's opening hand holds this many more cards (R182).
    EnemyOpeningCards { n: i32 },
    /// The enemy has this many more crystals every turn: its `manaBonus` and `manaCap` both rise (R181).
    EnemyMana { n: i32 },
    /// The human's opening hand holds this many more cards (R182).
    OwnOpeningCards { n: i32 },
    /// The human's hero starts with this much Armor (R2922000).
    OwnArmor { n: i32 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RunEventDef {
    pub id: String,
    pub text: String,
    pub options: Vec<RunEventOption>,
}

/// An event's choice and what it changes. One the run cannot pay, or whose max HP it cannot spare
/// ([[R3584001]]), is refused.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RunEventOption {
    pub text: String,
    #[serde(default)]
    pub max_hp: i32,
    #[serde(default)]
    pub coins: i32,
    #[serde(default)]
    pub tickets: i32,
    #[serde(default)]
    pub card: bool,
    #[serde(default)]
    pub artifact: bool,
}

/// DR8: a curse tier, taken at the start; its points raise the score, its `fight_effect` strengthens every
/// enemy (R2922001).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RunCurseDef {
    pub id: String,
    pub name: String,
    pub text: String,
    pub points: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub fight_effect: Option<RunFightEffect>,
}

/// Pseudo cards, bosses, artifacts, blessings, events and curses until the designer's lists land. Parsed
/// per call: a pure crate keeps no statics.
pub fn run_placeholder_content() -> RunContent {
    serde_json::from_str(include_str!("placeholder.json")).expect("placeholder.json is valid content")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum RunNodeKind {
    Fight,
    Elite,
    Ghost,
    MiniBoss,
    Boss,
    Shop,
    Campfire,
    Event,
    Chest,
    Shrine,
}

impl RunNodeKind {
    pub fn is_fight(self) -> bool {
        matches!(
            self,
            RunNodeKind::Fight
                | RunNodeKind::Elite
                | RunNodeKind::Ghost
                | RunNodeKind::MiniBoss
                | RunNodeKind::Boss
        )
    }

    pub fn is_boss(self) -> bool {
        matches!(self, RunNodeKind::MiniBoss | RunNodeKind::Boss)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunByFight {
    pub fight: i32,
    pub elite: i32,
    pub ghost: i32,
    pub mini_boss: i32,
    pub boss: i32,
}

impl RunByFight {
    pub fn of(&self, kind: RunNodeKind) -> i32 {
        match kind {
            RunNodeKind::Fight => self.fight,
            RunNodeKind::Elite => self.elite,
            RunNodeKind::Ghost => self.ghost,
            RunNodeKind::MiniBoss => self.mini_boss,
            RunNodeKind::Boss => self.boss,
            _ => 0,
        }
    }
}

/// What carries between runs (DR3): the starting deck's level, the cards and artifacts extracted and, in
/// the Campaign, the account's collection (an extracted card enters a deck only if owned). The caller
/// keeps it: the device in the Sandbox, the account in the Campaign.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RunUnlocks {
    pub level: usize,
    pub cards: Vec<String>,
    pub artifacts: Vec<String>,
    /// The account's cards in the Campaign; none in the Sandbox (no ownership asked).
    #[serde(default)]
    pub owned: Option<Vec<String>>,
}

impl Default for RunUnlocks {
    fn default() -> Self {
        RunUnlocks {
            level: 1,
            cards: Vec::new(),
            artifacts: Vec::new(),
            owned: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RunSetup {
    /// `RUN_SEED_LENGTH` capital letters (`run_seed`, `run_daily_seed`).
    pub seed: String,
    pub starter: Vec<String>,
    #[serde(default)]
    pub artifacts: Vec<String>,
    #[serde(default)]
    pub curses: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RunFile {
    pub setup: RunSetup,
    pub unlocks: RunUnlocks,
    pub log: Vec<RunAction>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RunNode {
    pub kind: RunNodeKind,
    #[serde(default)]
    pub enemy: Option<RunEnemy>,
    #[serde(default)]
    pub event: Option<String>,
    #[serde(default)]
    pub artifact: Option<String>,
    /// R3583000: its column of the map's grid, for drawing; `Go`'s `col` is its index in its row.
    pub column: usize,
    /// R3583000: the indices of the next row's nodes it leads to, ascending; none for the final boss.
    pub next: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RunEnemy {
    pub id: String,
    pub name: String,
    /// R3586000: its tier from 1, set by its row: the `RUN_TIERS` row (`RUN_ELITE_TIERS` for an elite) its
    /// fight plays (R3586001). A fight kept before tiers (R3476000) reads 0, which no table holds, and
    /// resumes on its own kept setup.
    #[serde(default)]
    pub tier: usize,
    pub deck: Vec<String>,
    pub artifacts: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RunCard {
    pub id: String,
    pub radiant: bool,
    pub buffs: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RunArtifact {
    pub id: String,
    pub level: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum RunPackKind {
    /// The cards of the deck just beaten, its boss cards included.
    Boss,
    Random,
    Set {
        set: SetName,
    },
    CardType {
        card_type: CardType,
    },
    Tag {
        tag: String,
    },
    Rarity {
        rarity: PrintedRarity,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum RunShopGood {
    Card { id: String },
    Artifact { id: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RunShopItem {
    pub good: RunShopGood,
    pub price: i32,
    pub sold: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "phase", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum RunPhase {
    Map,
    Fight,
    Reward {
        artifact: Option<String>,
        packs: Vec<RunPackKind>,
    },
    Pack {
        cards: Vec<String>,
        keep: usize,
    },
    ExtractCard,
    ExtractArtifact,
    Shop {
        stock: Vec<RunShopItem>,
    },
    Campfire,
    Event {
        id: String,
    },
    Shrine {
        offers: Vec<String>,
    },
    Won,
    Dead,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum RunAction {
    Go {
        col: usize,
    },
    FightOver {
        won: bool,
        hp: i32,
        #[serde(default)]
        damage_dealt: i32,
        #[serde(default)]
        healing_done: i32,
        #[serde(default)]
        cards_drawn: i32,
        #[serde(default)]
        turns: i32,
    },
    TakeArtifact {
        take: bool,
    },
    OpenPack {
        index: usize,
    },
    Keep {
        cards: Vec<String>,
    },
    Extract {
        index: Option<usize>,
    },
    Buy {
        index: usize,
    },
    RemoveCard {
        index: usize,
    },
    RemoveCards {
        indices: Vec<usize>,
    },
    MakeRadiant {
        index: usize,
    },
    Buff {
        index: usize,
    },
    LevelArtifact {
        index: usize,
    },
    /// A campfire's rest: `RUN_CAMPFIRE_MAX_HP` more max HP for the rest of the run. Spelled `heal` in logs
    /// kept before #3644, which reads as it.
    #[serde(alias = "heal")]
    GainMaxHp,
    Choose {
        index: usize,
    },
    Bless {
        index: Option<usize>,
    },
    Leave,
    Abandon,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RunStats {
    pub nodes_visited: i32,
    pub fights_won: i32,
    pub elites_won: i32,
    pub ghosts_won: i32,
    pub mini_bosses_won: i32,
    pub bosses_won: i32,
    pub damage_dealt: i32,
    pub healing_done: i32,
    pub cards_drawn: i32,
    pub turns: i32,
    pub damage_taken: i32,
    pub healed: i32,
    pub coins_earned: i32,
    pub coins_spent: i32,
    pub tickets_earned: i32,
    pub tickets_spent: i32,
    pub cards_kept: i32,
    pub cards_bought: i32,
    pub cards_removed: i32,
    pub cards_made_radiant: i32,
    pub cards_buffed: i32,
    pub packs_skipped: i32,
    pub artifacts_taken: i32,
    pub artifacts_leveled: i32,
    pub blessings_taken: i32,
    pub events_seen: i32,
    pub chests_opened: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RunState {
    pub seed: String,
    pub rng_cursor: u32,
    /// Rows of nodes, the first the bottom; `Go` steps onto a node the one stood on leads to, or any node of
    /// the first row before the first step (R3583000).
    pub map: Vec<Vec<RunNode>>,
    pub row: Option<usize>,
    pub col: usize,
    pub hp: i32,
    /// The run's permanent max-HP changes (each win's `RUN_WIN_MAX_HP`, campfire's `RUN_CAMPFIRE_MAX_HP`,
    /// event option's `max_hp`), so `run_fold` replays them.
    #[serde(default)]
    pub max_hp_bonus: i32,
    pub deck: Vec<RunCard>,
    pub artifacts: Vec<RunArtifact>,
    pub blessings: Vec<String>,
    pub curses: Vec<String>,
    pub coins: i32,
    pub tickets: i32,
    pub extracted_cards: Vec<String>,
    pub extracted_artifacts: Vec<String>,
    pub phase: RunPhase,
    pub stats: RunStats,
}

const SEED_LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// DR2: a seed of `RUN_SEED_LENGTH` capital letters drawn from any text, such as a client-rolled number.
pub fn run_seed(source: &str) -> String {
    let mut rng = Rng::new(source, 0);
    (0..RUN_SEED_LENGTH)
        .filter_map(|_| rng.pick(SEED_LETTERS).map(|b| char::from(*b)))
        .collect()
}

/// DR2: the daily run's seed from the date (as the client writes it, `2026-11-01`) and the day's run number,
/// so everyone's nth run of a day shares one seed.
pub fn run_daily_seed(date: &str, run: u32) -> String {
    run_seed(&format!("daily:{date}:{run}"))
}

fn seed_is_valid(seed: &str) -> bool {
    seed.len() == RUN_SEED_LENGTH && seed.bytes().all(|b| SEED_LETTERS.contains(&b))
}

const SLOT_NAMES: [&str; RUN_SLOT_COUNT] = ["Common", "Rare", "Epic", "Legendary", "Mythic", "Anything"];

fn card_def<'a>(content: &'a RunContent, id: &str) -> Option<&'a RunPoolCard> {
    content.pool.iter().find(|c| c.id == id)
}

fn passive_def<'a>(content: &'a RunContent, id: &str) -> Option<&'a RunPassiveDef> {
    content.passives.iter().find(|p| p.id == id)
}

fn is_boss_card(card: &RunPoolCard) -> bool {
    SINGLE_PLAYER_SETS.contains(&card.set)
}

fn slot_needed(card: &RunPoolCard) -> usize {
    if is_boss_card(card) {
        return SLOT_NAMES.len() - 1;
    }
    match card.rarity {
        PrintedRarity::Common => 0,
        PrintedRarity::Rare => 1,
        PrintedRarity::Epic => 2,
        PrintedRarity::Legendary => 3,
        PrintedRarity::Mythic => 4,
    }
}

/// R5737000: how the deck fills the level's slots (`SLOT_NAMES`' counts), as `run_check_setup` judges
/// them. Each card, lowest need first, takes the lowest open slot that takes it; a card no open slot
/// takes is counted on its own need's row, so a row holds more than the level's count exactly when the
/// deck is refused for its slots. An id outside the pool fills nothing; a level past the ladder has no
/// slots.
pub fn run_slot_fill(starter: &[String], level: usize, content: &RunContent) -> [usize; RUN_SLOT_COUNT] {
    let mut open = level
        .checked_sub(1)
        .and_then(|i| RUN_SLOT_LADDER.get(i))
        .copied()
        .unwrap_or_default();
    let mut needs: Vec<usize> = starter
        .iter()
        .filter_map(|id| card_def(content, id).map(slot_needed))
        .collect();
    needs.sort_unstable();
    let mut fill = [0; RUN_SLOT_COUNT];
    for need in needs {
        let slot = (need..RUN_SLOT_COUNT).find(|k| open[*k] > 0).unwrap_or(need);
        open[slot] = open[slot].saturating_sub(1);
        fill[slot] += 1;
    }
    fill
}

fn by<K: PartialEq + Copy>(rows: &[(K, i32)], key: K) -> i32 {
    rows.iter().find(|(k, _)| *k == key).map_or(0, |(_, n)| *n)
}

pub fn run_artifact_points(content: &RunContent, id: &str) -> i32 {
    passive_def(content, id)
        .and_then(|p| p.tier)
        .map_or(0, |t| by(&RUN_TIER_POINTS, t))
}

/// DR3: the starting deck is `RUN_STARTER_SIZE` distinct cards, each starting or extracted (owned, in the
/// Campaign; a boss card excepted), fitting the level's slots; plus at most `RUN_STARTER_ARTIFACTS_MAX`
/// starting or extracted artifacts worth at most `RUN_STARTER_ARTIFACT_POINTS`.
pub fn run_check_setup(setup: &RunSetup, unlocks: &RunUnlocks, content: &RunContent) -> Result<(), String> {
    if !seed_is_valid(&setup.seed) {
        return Err(format!(
            "a seed is {RUN_SEED_LENGTH} capital letters, not {:?}",
            setup.seed
        ));
    }
    if setup.starter.len() != RUN_STARTER_SIZE {
        return Err(format!(
            "a starting deck holds {RUN_STARTER_SIZE} cards, not {}",
            setup.starter.len()
        ));
    }
    let mut needs = Vec::new();
    for (i, id) in setup.starter.iter().enumerate() {
        if setup.starter[..i].contains(id) {
            return Err(format!("{id} is in the starting deck twice"));
        }
        let Some(card) = card_def(content, id) else {
            return Err(format!("{id} is no card of the run's pool"));
        };
        if !content.starter_access.contains(id) {
            if !unlocks.cards.contains(id) {
                return Err(format!("{id} is not unlocked: extract it at a mini-boss first"));
            }
            if let Some(owned) = &unlocks.owned
                && !is_boss_card(card)
                && !owned.contains(id)
            {
                return Err(format!("{id} is unlocked, but the account does not own it"));
            }
        }
        needs.push(slot_needed(card));
    }
    let slots = unlocks
        .level
        .checked_sub(1)
        .and_then(|i| RUN_SLOT_LADDER.get(i))
        .ok_or_else(|| format!("there is no level {}", unlocks.level))?;
    for (k, name) in SLOT_NAMES.iter().enumerate() {
        let cards = needs.iter().filter(|n| **n >= k).count();
        let open: usize = slots[k..].iter().sum();
        if cards > open {
            return Err(format!(
                "{cards} cards need a slot of {name} or better, and level {} has {open}",
                unlocks.level
            ));
        }
    }
    if setup.artifacts.len() > RUN_STARTER_ARTIFACTS_MAX {
        return Err(format!(
            "a run starts with at most {RUN_STARTER_ARTIFACTS_MAX} relics"
        ));
    }
    for (i, id) in setup.artifacts.iter().enumerate() {
        if setup.artifacts[..i].contains(id) {
            return Err(format!("{id} is taken twice"));
        }
        let Some(def) = passive_def(content, id) else {
            return Err(format!("{id} is no relic"));
        };
        if !matches!(def.kind, RunPassiveKind::Combat | RunPassiveKind::Economic) || def.unobtainable {
            return Err(format!("{id} cannot start a run"));
        }
        if !def.starter && !unlocks.artifacts.contains(id) {
            return Err(format!("{id} is not unlocked: extract it at a final boss first"));
        }
    }
    let points: i32 = setup
        .artifacts
        .iter()
        .map(|id| run_artifact_points(content, id))
        .sum();
    if points > RUN_STARTER_ARTIFACT_POINTS {
        return Err(format!(
            "the relics are worth {points} points, over {RUN_STARTER_ARTIFACT_POINTS}"
        ));
    }
    for (i, id) in setup.curses.iter().enumerate() {
        if setup.curses[..i].contains(id) {
            return Err(format!("{id} is taken twice"));
        }
        if !content.curses.iter().any(|c| &c.id == id) {
            return Err(format!("{id} is no curse"));
        }
    }
    Ok(())
}

fn check_content(content: &RunContent) -> Result<(), String> {
    for tier in [
        RunNodeKind::Fight,
        RunNodeKind::Elite,
        RunNodeKind::MiniBoss,
        RunNodeKind::Boss,
    ] {
        if !content.enemies.iter().any(|e| e.tier == tier) {
            return Err(format!("the content has no {tier:?} enemy"));
        }
    }
    if content.events.is_empty() {
        return Err("the content has no event".into());
    }
    Ok(())
}

pub fn run_create(setup: &RunSetup, unlocks: &RunUnlocks, content: &RunContent) -> Result<RunState, String> {
    run_check_setup(setup, unlocks, content)?;
    check_content(content)?;
    let mut rng = Rng::new(&setup.seed, 0);
    let held: Vec<&str> = setup.artifacts.iter().map(String::as_str).collect();
    let map = deal_map(content, &held, &mut rng);
    let mut state = RunState {
        seed: setup.seed.clone(),
        rng_cursor: 0,
        map,
        row: None,
        col: 0,
        hp: RUN_MAX_HP,
        max_hp_bonus: 0,
        deck: setup
            .starter
            .iter()
            .map(|id| RunCard {
                id: id.clone(),
                radiant: false,
                buffs: 0,
            })
            .collect(),
        artifacts: setup
            .artifacts
            .iter()
            .map(|id| RunArtifact {
                id: id.clone(),
                level: 1,
            })
            .collect(),
        blessings: Vec::new(),
        curses: setup.curses.clone(),
        coins: 0,
        tickets: 0,
        extracted_cards: Vec::new(),
        extracted_artifacts: Vec::new(),
        phase: RunPhase::Map,
        stats: RunStats::default(),
    };
    state.hp = run_max_hp(&state, content);
    state.rng_cursor = rng.cursor();
    Ok(state)
}

fn weighted<T: Copy>(rows: &[(T, i32)], rng: &mut Rng) -> T {
    let total: i32 = rows.iter().map(|(_, w)| w).sum();
    let mut roll = rng.int(total);
    for (item, w) in rows {
        if roll < *w {
            return *item;
        }
        roll -= w;
    }
    rows[rows.len() - 1].0
}

fn open_pool(content: &RunContent) -> impl Iterator<Item = &RunPoolCard> {
    content.pool.iter().filter(|c| !is_boss_card(c))
}

/// The pool's cards outside `deck`, in pool order: one pass over the pool with one set built up
/// front, so each card roll (shop stock, fight-deck fill, the event card pick) scans the pool once.
fn pool_outside_deck<'a>(content: &'a RunContent, deck: &BTreeSet<&str>) -> Vec<&'a RunPoolCard> {
    open_pool(content)
        .filter(|c| !deck.contains(c.id.as_str()))
        .collect()
}

/// The passives an artifact roll may deal, in content order: a player's, not Unobtainable, not held,
/// of `least` or better. One pass over the passives with one set built up front.
fn matching_passives<'a>(
    content: &'a RunContent,
    held: &BTreeSet<&str>,
    least: Option<RunTier>,
) -> Vec<&'a RunPassiveDef> {
    content
        .passives
        .iter()
        .filter(|p| matches!(p.kind, RunPassiveKind::Combat | RunPassiveKind::Economic))
        .filter(|p| !p.unobtainable && !held.contains(p.id.as_str()))
        .filter(|p| least.is_none_or(|least| p.tier.is_some_and(|t| t >= least)))
        .collect()
}

fn deal_deck(content: &RunContent, own: &[String], rng: &mut Rng) -> Vec<String> {
    let own_set: BTreeSet<&str> = own.iter().map(String::as_str).collect();
    let rest: Vec<&String> = pool_outside_deck(content, &own_set)
        .into_iter()
        .map(|c| &c.id)
        .collect();
    let fill = RUN_ENEMY_DECK_SIZE.saturating_sub(own.len());
    // The whole list is shuffled even for a few cards or none: the draws move the cursor every later roll
    // reads, so a partial deal would change what a saved run's seed deals.
    own.iter()
        .chain(rng.shuffle(&rest).into_iter().take(fill))
        .cloned()
        .collect()
}

/// An artifact any roll may deal: a player's, not Unobtainable, not held, of `least` or better.
fn random_artifact(
    content: &RunContent,
    held: &[&str],
    least: Option<RunTier>,
    rng: &mut Rng,
) -> Option<String> {
    let held_set: BTreeSet<&str> = held.iter().copied().collect();
    let open = matching_passives(content, &held_set, least);
    rng.pick(&open).map(|p| p.id.clone())
}

/// §15.7's roll for a won fight's artifact: one at `RUN_ARTIFACT_PERCENT` of `kind`, of `least` or
/// better, not held.
fn roll_reward_artifact(
    state: &RunState,
    content: &RunContent,
    kind: RunNodeKind,
    least: Option<RunTier>,
    rng: &mut Rng,
) -> Option<String> {
    if rng.int(PERCENT) < RUN_ARTIFACT_PERCENT.of(kind) {
        random_artifact(content, &held_ids(state), least, rng)
    } else {
        None
    }
}

fn fight_node(content: &RunContent, kind: RunNodeKind, tier: usize, held: &[&str], rng: &mut Rng) -> RunNode {
    if kind == RunNodeKind::Ghost {
        let enemy = RunEnemy {
            id: "ghost".into(),
            name: "Ghost".into(),
            tier,
            deck: deal_deck(content, &[], rng),
            artifacts: Vec::new(),
        };
        return RunNode {
            kind,
            enemy: Some(enemy),
            event: None,
            artifact: None,
            column: 0,
            next: Vec::new(),
        };
    }
    let defs: Vec<&RunEnemyDef> = content.enemies.iter().filter(|e| e.tier == kind).collect();
    let def = *rng.pick(&defs).expect("check_content keeps every tier");
    let enemy = RunEnemy {
        id: def.id.clone(),
        name: def.name.clone(),
        tier,
        deck: deal_deck(content, &def.deck, rng),
        artifacts: def.artifacts.clone(),
    };
    let artifact = match kind {
        RunNodeKind::Boss => def.drop.clone(),
        RunNodeKind::MiniBoss => def
            .drop
            .clone()
            .or_else(|| random_artifact(content, held, Some(RUN_MINI_BOSS_DROP_TIER), rng)),
        _ => None,
    };
    RunNode {
        kind,
        enemy: Some(enemy),
        event: None,
        artifact,
        column: 0,
        next: Vec::new(),
    }
}

fn tile_node(content: &RunContent, kind: RunNodeKind, rng: &mut Rng) -> RunNode {
    let event =
        (kind == RunNodeKind::Event).then(|| rng.pick(&content.events).expect("check_content").id.clone());
    RunNode {
        kind,
        enemy: None,
        event,
        artifact: None,
        column: 0,
        next: Vec::new(),
    }
}

struct Spot {
    column: usize,
    next: Vec<usize>,
    fight: bool,
}

fn is_boss_row(row: usize) -> bool {
    (row + 1).is_multiple_of(RUN_ACT_ROWS + 1)
}

/// R3586000: the tier of a fight on map row `row`, from 1: act `a`'s rows spread evenly over its
/// `RUN_ACT_TIERS` tiers from `a × (RUN_ACT_TIERS + 1) + 1`, its boss's row one above.
fn row_tier(row: usize) -> usize {
    let (act, at) = (row / (RUN_ACT_ROWS + 1), row % (RUN_ACT_ROWS + 1));
    let first = act * (RUN_ACT_TIERS + 1) + 1;
    if at == RUN_ACT_ROWS {
        first + RUN_ACT_TIERS
    } else {
        first + at * RUN_ACT_TIERS / RUN_ACT_ROWS
    }
}

fn crosses((a, b): (usize, usize), (c, d): (usize, usize)) -> bool {
    (a < c && b > d) || (a > c && b < d)
}

/// R3583000: one act's rows before its boss, from `RUN_MAP_PATHS` seeded walks up the grid, each from its
/// own column; a step goes left, straight or right, never across an earlier walk's edge. Every visited
/// node and taken edge is kept; the last row leads to the boss.
fn act_spots(rng: &mut Rng) -> Vec<Vec<Spot>> {
    let columns: Vec<usize> = (0..RUN_MAP_COLUMNS).collect();
    let mut walks: Vec<Vec<usize>> = Vec::new();
    for start in rng.shuffle(&columns).into_iter().take(RUN_MAP_PATHS) {
        let mut walk = vec![start];
        for row in 1..RUN_ACT_ROWS {
            let from = walk[row - 1];
            let options: Vec<usize> = [from.checked_sub(1), Some(from), Some(from + 1)]
                .into_iter()
                .flatten()
                .filter(|to| *to < RUN_MAP_COLUMNS)
                .filter(|to| !walks.iter().any(|w| crosses((w[row - 1], w[row]), (from, *to))))
                .collect();
            walk.push(*rng.pick(&options).expect("going straight up crosses no edge"));
        }
        walks.push(walk);
    }
    let at = |row: usize| -> Vec<usize> {
        let mut cols: Vec<usize> = walks.iter().map(|w| w[row]).collect();
        cols.sort_unstable();
        cols.dedup();
        cols
    };
    (0..RUN_ACT_ROWS)
        .map(|row| {
            let above = if row + 1 < RUN_ACT_ROWS {
                at(row + 1)
            } else {
                Vec::new()
            };
            at(row)
                .into_iter()
                .map(|column| {
                    let mut next: Vec<usize> = if row + 1 == RUN_ACT_ROWS {
                        vec![0]
                    } else {
                        walks
                            .iter()
                            .filter(|w| w[row] == column)
                            .filter_map(|w| above.iter().position(|c| *c == w[row + 1]))
                            .collect()
                    };
                    next.sort_unstable();
                    next.dedup();
                    Spot {
                        column,
                        next,
                        fight: false,
                    }
                })
                .collect()
        })
        .collect()
}

/// R3583000: the whole map's spots, act by act: its rows, then its boss's one middle-column node, which
/// leads to every node of the next act's first row (none after the last).
fn lay_out(rng: &mut Rng) -> Vec<Vec<Spot>> {
    let acts: Vec<Vec<Vec<Spot>>> = (0..RUN_ACTS).map(|_| act_spots(rng)).collect();
    let firsts: Vec<usize> = acts.iter().map(|act| act.first().map_or(0, Vec::len)).collect();
    let mut rows = Vec::new();
    for (a, act) in acts.into_iter().enumerate() {
        rows.extend(act);
        rows.push(vec![Spot {
            column: RUN_MAP_COLUMNS / 2,
            next: (0..firsts.get(a + 1).copied().unwrap_or(0)).collect(),
            fight: true,
        }]);
    }
    rows
}

fn route_fights(rows: &[Vec<Spot>]) -> (i32, i32) {
    let mut counts: Vec<(i32, i32)> = rows
        .first()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .map(|s| (i32::from(s.fight), i32::from(s.fight)))
        .collect();
    for pair in rows.windows(2) {
        let (below, above) = (&pair[0], &pair[1]);
        counts = above
            .iter()
            .enumerate()
            .map(|(i, spot)| {
                let from: Vec<(i32, i32)> = below
                    .iter()
                    .zip(&counts)
                    .filter(|(s, _)| s.next.contains(&i))
                    .map(|(_, count)| *count)
                    .collect();
                let own = i32::from(spot.fight);
                let fewest = from.iter().map(|c| c.0).min().expect("every node is a walk's");
                let most = from.iter().map(|c| c.1).max().expect("every node is a walk's");
                (fewest + own, most + own)
            })
            .collect();
    }
    let fewest = counts.iter().map(|c| c.0).min().unwrap_or(0);
    let most = counts.iter().map(|c| c.1).max().unwrap_or(0);
    (fewest, most)
}

/// A list length as a capped whole number: `i32::MAX` past its range.
fn saturating_len(len: usize) -> i32 {
    jackioh_engine::capped_i32(len)
}

/// R3583001: which nodes are fights, so every route to the final boss holds `RUN_ROUTE_FIGHTS_MIN` to
/// `RUN_ROUTE_FIGHTS_MAX` fights and `RUN_ROUTE_TILES_MIN` tiles (every route holds every row once, so
/// tiles are rows less fights). Bosses and the first row are fights; every other node is one at the
/// chance that puts a route at the bounds' middle. Then, while a route breaks a bound, a whole row turns
/// fights (too few) or tiles (too many): a row of the other kind alone while the fewest-to-most spread
/// fits the bounds (moves every route by one, never overshoots), else a row of both kinds. It ends on
/// the run's own `Rng`, with no deal again.
fn place_fights(rows: &mut [Vec<Spot>], rng: &mut Rng) {
    let len = saturating_len(rows.len());
    let most_allowed = RUN_ROUTE_FIGHTS_MAX.min(len - RUN_ROUTE_TILES_MIN);
    for spot in rows.iter_mut().take(1).flatten() {
        spot.fight = true;
    }
    let free: Vec<usize> = (1..rows.len()).filter(|r| !is_boss_row(*r)).collect();
    let free_len = saturating_len(free.len());
    let middle = (RUN_ROUTE_FIGHTS_MIN + most_allowed) / 2 - (len - free_len);
    for &r in &free {
        for spot in &mut rows[r] {
            spot.fight = rng.int(free_len) < middle;
        }
    }
    loop {
        let (fewest, most) = route_fights(rows);
        let raise = fewest < RUN_ROUTE_FIGHTS_MIN;
        if !raise && most <= most_allowed {
            return;
        }
        let fits = most - fewest <= most_allowed - RUN_ROUTE_FIGHTS_MIN;
        let other: Vec<usize> = free
            .iter()
            .copied()
            .filter(|r| rows[*r].iter().all(|s| s.fight != raise))
            .collect();
        let mixed: Vec<usize> = free
            .iter()
            .copied()
            .filter(|r| rows[*r].iter().any(|s| s.fight) && rows[*r].iter().any(|s| !s.fight))
            .collect();
        let pool = if fits && !other.is_empty() { other } else { mixed };
        let row = *rng.pick(&pool).expect("the route bounds fit the map (config.rs)");
        for spot in &mut rows[row] {
            spot.fight = raise;
        }
    }
}

/// §15.5: a fight node is an Elite at `RUN_ELITE_PERCENT`, else a Ghost at `RUN_GHOST_PERCENT`, else a
/// Fight; the second roll is drawn only when the first is no Elite.
fn fight_kind(rng: &mut Rng) -> RunNodeKind {
    if rng.int(PERCENT) < RUN_ELITE_PERCENT {
        RunNodeKind::Elite
    } else if rng.int(PERCENT) < RUN_GHOST_PERCENT {
        RunNodeKind::Ghost
    } else {
        RunNodeKind::Fight
    }
}

/// DR4, R3583000: the whole map, dealt at the start: `RUN_ACTS` acts of `RUN_ACT_ROWS` rows from seeded
/// walks, each ending at its boss's one-node row, the fights placed so every route holds the bounds
/// (R3583001), then each node's kind (`fight_kind`) and contents: each enemy at its row's tier (R3586000,
/// no draw), a tile's by `RUN_TILE_WEIGHTS`.
fn deal_map(content: &RunContent, held: &[&str], rng: &mut Rng) -> Vec<Vec<RunNode>> {
    let mut spots = lay_out(rng);
    place_fights(&mut spots, rng);
    let last = spots.len().saturating_sub(1);
    let mut rows = Vec::new();
    for (r, row) in spots.into_iter().enumerate() {
        let mut nodes = Vec::new();
        for spot in row {
            let node = if is_boss_row(r) {
                let boss = if r == last {
                    RunNodeKind::Boss
                } else {
                    RunNodeKind::MiniBoss
                };
                fight_node(content, boss, row_tier(r), held, rng)
            } else if spot.fight {
                fight_node(content, fight_kind(rng), row_tier(r), held, rng)
            } else {
                tile_node(content, weighted(&RUN_TILE_WEIGHTS, rng), rng)
            };
            nodes.push(RunNode {
                column: spot.column,
                next: spot.next,
                ..node
            });
        }
        rows.push(nodes);
    }
    rows
}

pub fn run_node(state: &RunState) -> Option<&RunNode> {
    state.row.map(|r| &state.map[r][state.col])
}

/// R3583000: the next row's nodes `Go` may step onto, by index: all of the first row before the first step,
/// then those the node stood on leads to.
pub fn run_next_cols(state: &RunState) -> Vec<usize> {
    match run_node(state) {
        Some(node) => node.next.clone(),
        None => (0..state.map.first().map_or(0, Vec::len)).collect(),
    }
}

pub fn run_enemy(state: &RunState) -> Option<&RunEnemy> {
    match state.phase {
        RunPhase::Fight => run_node(state).and_then(|n| n.enemy.as_ref()),
        _ => None,
    }
}

fn passive_total(state: &RunState, content: &RunContent, read: impl Fn(RunEffect) -> Option<i32>) -> i32 {
    let artifacts = state.artifacts.iter().map(|a| (a.id.as_str(), a.level));
    let blessings = state.blessings.iter().map(|b| (b.as_str(), 1));
    artifacts
        .chain(blessings)
        .filter_map(|(id, times)| {
            passive_def(content, id)
                .and_then(|p| p.effect)
                .and_then(&read)
                .map(|n| n * times)
        })
        .sum()
}

pub fn run_max_hp(state: &RunState, content: &RunContent) -> i32 {
    RUN_MAX_HP
        + state.max_hp_bonus
        + passive_total(state, content, |e| match e {
            RunEffect::MaxHp { n } => Some(n),
            _ => None,
        })
}

pub fn run_curse_points(state: &RunState, content: &RunContent) -> i32 {
    state
        .curses
        .iter()
        .filter_map(|id| content.curses.iter().find(|c| &c.id == id))
        .map(|c| c.points)
        .sum()
}

/// DR9: the score's five sums before its percents, each times its weight: rows reached, fights won by kind,
/// and what the reports dealt, healed and drew.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RunScoreTerms {
    pub rows: i64,
    pub wins: i64,
    pub damage: i64,
    pub healing: i64,
    pub drawn: i64,
}

impl RunScoreTerms {
    pub fn sum(&self) -> i64 {
        self.rows + self.wins + self.damage + self.healing + self.drawn
    }
}

pub fn run_score_terms(state: &RunState) -> RunScoreTerms {
    let s = &state.stats;
    let won = |kind: RunNodeKind, n: i32| i64::from(RUN_SCORE_FIGHT.of(kind)) * i64::from(n);
    let normal = s.fights_won - s.elites_won - s.ghosts_won - s.mini_bosses_won - s.bosses_won;
    let rows = state.row.map_or(0, |r| r + 1);
    RunScoreTerms {
        rows: RUN_SCORE_ROW * i64::try_from(rows).unwrap_or(0),
        wins: won(RunNodeKind::Fight, normal)
            + won(RunNodeKind::Elite, s.elites_won)
            + won(RunNodeKind::Ghost, s.ghosts_won)
            + won(RunNodeKind::MiniBoss, s.mini_bosses_won)
            + won(RunNodeKind::Boss, s.bosses_won),
        damage: RUN_SCORE_DAMAGE * i64::from(s.damage_dealt),
        healing: RUN_SCORE_HEALING * i64::from(s.healing_done),
        drawn: RUN_SCORE_CARD_DRAWN * i64::from(s.cards_drawn),
    }
}

/// DR9: the score so far: `run_score_terms`, times `RUN_SCORE_MINI_BOSS_PERCENT` per mini-boss and
/// `RUN_SCORE_FINAL_BOSS_PERCENT` for the final boss, plus `RUN_SCORE_CURSE_POINT_PERCENT` per curse point.
pub fn run_score(state: &RunState, content: &RunContent) -> i64 {
    let s = &state.stats;
    let mut score = run_score_terms(state).sum();
    let whole = i64::from(PERCENT);
    for _ in 0..s.mini_bosses_won {
        score = score * RUN_SCORE_MINI_BOSS_PERCENT / whole;
    }
    if s.bosses_won > 0 {
        score = score * RUN_SCORE_FINAL_BOSS_PERCENT / whole;
    }
    score * (whole + RUN_SCORE_CURSE_POINT_PERCENT * i64::from(run_curse_points(state, content))) / whole
}

pub fn run_embers(score: i64) -> i64 {
    score / RUN_SCORE_PER_EMBER
}

pub fn run_level_cost(level: usize) -> Option<i64> {
    level
        .checked_sub(1)
        .and_then(|step| RUN_LEVEL_EMBERS.get(step))
        .copied()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RunConstants {
    pub slot_ladder: Vec<[usize; RUN_SLOT_COUNT]>,
    pub starter_size: usize,
    pub starter_artifacts_max: usize,
    pub starter_artifact_points: i32,
    pub tier_points: Vec<(RunTier, i32)>,
    pub campfire_max_hp: i32,
    pub campfire_remove: usize,
    pub presets: Vec<RunPresetDeck>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RunPresetDeck {
    pub id: String,
    pub name: String,
    pub theme: String,
    pub cards: Vec<String>,
}

pub fn run_preset_decks() -> Vec<RunPresetDeck> {
    RUN_PRESET_DECKS
        .iter()
        .map(|(id, name, theme, cards)| RunPresetDeck {
            id: (*id).to_string(),
            name: (*name).to_string(),
            theme: (*theme).to_string(),
            cards: cards.iter().map(|card| (*card).to_string()).collect(),
        })
        .collect()
}

pub fn run_constants() -> RunConstants {
    RunConstants {
        slot_ladder: RUN_SLOT_LADDER.to_vec(),
        starter_size: RUN_STARTER_SIZE,
        starter_artifacts_max: RUN_STARTER_ARTIFACTS_MAX,
        starter_artifact_points: RUN_STARTER_ARTIFACT_POINTS,
        tier_points: RUN_TIER_POINTS.to_vec(),
        campfire_max_hp: RUN_CAMPFIRE_MAX_HP,
        campfire_remove: RUN_CAMPFIRE_REMOVE,
        presets: run_preset_decks(),
    }
}

/// What a shop's services cost this run, so the client states none (CLAUDE.md rule 9); each is the price
/// `apply` spends, the Coin ones through the same `discounted`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RunShopPrices {
    pub remove_coins: i32,
    pub radiant_tickets: i32,
    pub buff_tickets: i32,
    /// Tickets for each held relic's next level in `state.artifacts`' order (`RUN_LEVEL_TICKETS` times its
    /// level); `None` at `RUN_ARTIFACT_LEVEL_MAX`, and where the next level would change nothing
    /// (R9179000).
    pub level_tickets: Vec<Option<i32>>,
    /// Coins per shop item after the discount, in stock order; empty outside a shop.
    pub stock_coins: Vec<i32>,
}

pub fn run_shop_prices(state: &RunState, content: &RunContent) -> RunShopPrices {
    RunShopPrices {
        remove_coins: discounted(state, content, RUN_REMOVE_PRICE),
        radiant_tickets: RUN_RADIANT_TICKETS,
        buff_tickets: RUN_BUFF_TICKETS,
        level_tickets: state
            .artifacts
            .iter()
            .enumerate()
            .map(|(index, a)| {
                (a.level < RUN_ARTIFACT_LEVEL_MAX && !level_changes_nothing(state, content, index))
                    .then_some(RUN_LEVEL_TICKETS * a.level)
            })
            .collect(),
        stock_coins: match &state.phase {
            RunPhase::Shop { stock } => stock
                .iter()
                .map(|item| discounted(state, content, item.price))
                .collect(),
            _ => Vec::new(),
        },
    }
}

/// R9069000: whether `card` is on an Immutable face, which no Buff changes; a card the pool lacks is not.
pub(crate) fn no_buff_changes(content: &RunContent, card: &RunCard) -> bool {
    content.pool.iter().any(|c| {
        c.id == card.id
            && if card.radiant {
                c.immutable_radiant
            } else {
                c.immutable
            }
    })
}

/// R9179000: whether the next level of the held relic at `index` would change nothing: it only keeps more
/// cards and what is held already reaches `RUN_KEEP_MAX`. A limit that can pass, a small pack or a nearly full
/// deck, does not count. No relic is held past the end.
pub(crate) fn level_changes_nothing(state: &RunState, content: &RunContent, index: usize) -> bool {
    state
        .artifacts
        .get(index)
        .and_then(|a| passive_def(content, &a.id))
        .is_some_and(|p| matches!(p.effect, Some(RunEffect::KeepMore { .. })) && p.fight_effect.is_none())
        && keep_limit(state, content) >= RUN_KEEP_MAX
}

/// The run after one action a player takes now. Only here is a purchase that would change nothing refused, a
/// Buff (R9069000) or a relic's level (R9179000), so a log from before those refusals still folds (`run_fold`).
pub fn run_reduce(state: &RunState, content: &RunContent, action: &RunAction) -> Result<RunState, String> {
    if let (RunPhase::Shop { .. } | RunPhase::Campfire, RunAction::Buff { index }) = (&state.phase, action)
        && state
            .deck
            .get(*index)
            .is_some_and(|card| no_buff_changes(content, card))
    {
        return Err("a Buff can't change this card".into());
    }
    if let (RunPhase::Shop { .. }, RunAction::LevelArtifact { index }) = (&state.phase, action)
        && level_changes_nothing(state, content, *index)
    {
        return Err("that relic is at its highest level".into());
    }
    step(state, content, action)
}

/// `run_reduce` without the refusals of R9069000 and R9179000.
fn step(state: &RunState, content: &RunContent, action: &RunAction) -> Result<RunState, String> {
    let mut next = state.clone();
    let mut rng = Rng::new(&state.seed, state.rng_cursor);
    apply(&mut next, content, action, &mut rng)?;
    next.rng_cursor = rng.cursor();
    Ok(next)
}

/// The file's run replayed from its start. A recorded Buff of an Immutable card (R9069000) or a level that
/// changed nothing (R9179000) folds as it was played, its price spent; every other refusal is `run_reduce`'s.
pub fn run_fold(file: &RunFile, content: &RunContent) -> Result<RunState, String> {
    let mut state = run_create(&file.setup, &file.unlocks, content)?;
    for (at, action) in file.log.iter().enumerate() {
        state = step(&state, content, action).map_err(|e| format!("step {at}: {e}"))?;
    }
    Ok(state)
}

fn held_ids(state: &RunState) -> Vec<&str> {
    state.artifacts.iter().map(|a| a.id.as_str()).collect()
}

fn in_deck(state: &RunState, id: &str) -> bool {
    state.deck.iter().any(|d| d.id == id)
}

/// R2701000: the cards the deck may still gain before `RUN_DECK_MAX`.
fn deck_room(state: &RunState) -> usize {
    RUN_DECK_MAX.saturating_sub(state.deck.len())
}

#[derive(Clone, Copy)]
enum Currency {
    Coins,
    Tickets,
}

fn spend(state: &mut RunState, currency: Currency, price: i32) -> Result<(), String> {
    let (balance, spent, name) = match currency {
        Currency::Coins => (&mut state.coins, &mut state.stats.coins_spent, "Coins"),
        Currency::Tickets => (&mut state.tickets, &mut state.stats.tickets_spent, "Tickets"),
    };
    if price > *balance {
        return Err(format!("{price} {name} needed, {} held", *balance));
    }
    *balance -= price;
    *spent += price;
    Ok(())
}

fn earn(state: &mut RunState, coins: i32, tickets: i32) {
    state.coins += coins;
    state.tickets += tickets;
    state.stats.coins_earned += coins;
    state.stats.tickets_earned += tickets;
}

fn discounted(state: &RunState, content: &RunContent, price: i32) -> i32 {
    let off = passive_total(state, content, |e| match e {
        RunEffect::ShopDiscount { percent } => Some(percent),
        _ => None,
    });
    price * (PERCENT - off).max(0) / PERCENT
}

/// Runs `change`, then moves HP by the max's change: a higher max heals that much; HP never exceeds a
/// lower max.
fn with_max_hp(state: &mut RunState, content: &RunContent, change: impl FnOnce(&mut RunState)) {
    let before = run_max_hp(state, content);
    change(state);
    let after = run_max_hp(state, content);
    state.hp = (state.hp + (after - before).max(0)).min(after);
}

fn gain_artifact(state: &mut RunState, content: &RunContent, id: String) {
    with_max_hp(state, content, |s| s.artifacts.push(RunArtifact { id, level: 1 }));
    state.stats.artifacts_taken += 1;
}

fn make_radiant(state: &mut RunState, index: usize) -> Result<(), String> {
    let card = state.deck.get_mut(index).ok_or("no such card")?;
    if card.radiant {
        return Err(format!("{} is Radiant already", card.id));
    }
    card.radiant = true;
    state.stats.cards_made_radiant += 1;
    Ok(())
}

fn buff(state: &mut RunState, index: usize) -> Result<(), String> {
    state.deck.get_mut(index).ok_or("no such card")?.buffs += 1;
    state.stats.cards_buffed += 1;
    Ok(())
}

/// Appends `item` unless `out` holds it, so a list keeps its items in the order first seen.
fn add_new<T: PartialEq + Clone>(out: &mut Vec<T>, item: &T) {
    if !out.contains(item) {
        out.push(item.clone());
    }
}

fn distinct<T: PartialEq + Clone>(items: impl Iterator<Item = T>) -> Vec<T> {
    let mut out: Vec<T> = Vec::new();
    for item in items {
        add_new(&mut out, &item);
    }
    out
}

fn roll_packs(content: &RunContent, rng: &mut Rng) -> Vec<RunPackKind> {
    // Each list is in first-seen pool order, which `rng.pick` indexes into.
    let (mut sets, mut types, mut tags, mut rarities) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for card in open_pool(content) {
        add_new(&mut sets, &card.set);
        add_new(&mut types, &card.card_type);
        for tag in &card.tags {
            add_new(&mut tags, tag);
        }
        add_new(&mut rarities, &card.rarity);
    }
    let set = rng.pick(&sets).map(|s| RunPackKind::Set { set: *s });
    let filters = [
        rng.pick(&types).map(|t| RunPackKind::CardType { card_type: *t }),
        rng.pick(&tags).map(|t| RunPackKind::Tag { tag: t.clone() }),
        rng.pick(&rarities).map(|r| RunPackKind::Rarity { rarity: *r }),
    ];
    let filter = rng.pick(&filters).cloned().flatten();
    let packs = vec![
        RunPackKind::Boss,
        RunPackKind::Random,
        set.unwrap_or(RunPackKind::Random),
        filter.unwrap_or(RunPackKind::Random),
    ];
    debug_assert_eq!(packs.len(), RUN_REWARD_PACKS, "§15.7 deals four packs");
    packs
}

/// The kind a pack opens as. R8851003: a pack rolled for a tag since taken off every card, which a saved run
/// may still offer, opens as a random one.
fn opened_kind<'a>(content: &RunContent, kind: &'a RunPackKind) -> &'a RunPackKind {
    match kind {
        RunPackKind::Tag { tag } if !open_pool(content).any(|c| c.tags.contains(tag)) => &RunPackKind::Random,
        _ => kind,
    }
}

/// Whether a pack of the `opened_kind` admits the card.
fn pack_admits(kind: &RunPackKind, card: &RunPoolCard) -> bool {
    match kind {
        RunPackKind::Set { set } => card.set == *set,
        RunPackKind::CardType { card_type } => card.card_type == *card_type,
        RunPackKind::Tag { tag } => card.tags.contains(tag),
        RunPackKind::Rarity { rarity } => card.rarity == *rarity,
        RunPackKind::Boss | RunPackKind::Random => true,
    }
}

fn open_pack(state: &RunState, content: &RunContent, kind: &RunPackKind, rng: &mut Rng) -> Vec<String> {
    let kind = opened_kind(content, kind);
    let candidates: Vec<String> = match kind {
        RunPackKind::Boss => {
            let deck = run_node(state)
                .and_then(|n| n.enemy.as_ref())
                .map_or(&[][..], |e| &e.deck[..]);
            distinct(deck.iter().filter(|id| !in_deck(state, id)).cloned())
        }
        _ => open_pool(content)
            .filter(|c| !in_deck(state, &c.id))
            .filter(|c| pack_admits(kind, c))
            .map(|c| c.id.clone())
            .collect(),
    };
    let more = passive_total(state, content, |e| match e {
        RunEffect::PackSize { n } => Some(n),
        _ => None,
    });
    let size = RUN_PACK_SIZE + usize::try_from(more).unwrap_or(0);
    rng.shuffle(&candidates).into_iter().take(size).collect()
}

/// The most cards a pack keeps with everything held (§15.4), before the pack's size and the deck's room.
fn keep_limit(state: &RunState, content: &RunContent) -> usize {
    let more = passive_total(state, content, |e| match e {
        RunEffect::KeepMore { n } => Some(n),
        _ => None,
    });
    (RUN_KEEP + usize::try_from(more).unwrap_or(0)).min(RUN_KEEP_MAX)
}

fn keep_count(state: &RunState, content: &RunContent, shown: usize) -> usize {
    keep_limit(state, content).min(shown).min(deck_room(state))
}

fn roll_shop(state: &RunState, content: &RunContent, rng: &mut Rng) -> Vec<RunShopItem> {
    let deck: BTreeSet<&str> = state.deck.iter().map(|c| c.id.as_str()).collect();
    let cards = pool_outside_deck(content, &deck);
    let mut stock: Vec<RunShopItem> = rng
        .shuffle(&cards)
        .iter()
        .take(RUN_SHOP_CARDS)
        .map(|c| RunShopItem {
            good: RunShopGood::Card { id: c.id.clone() },
            price: by(&RUN_CARD_PRICE, c.rarity),
            sold: false,
        })
        .collect();
    let mut held: Vec<String> = held_ids(state).into_iter().map(String::from).collect();
    // One passives scan for every artifact slot: the growing `held` is a cheap re-filter of the
    // small precomputed list, in the same content order each slot's own scan would give.
    let initial: BTreeSet<&str> = held.iter().map(String::as_str).collect();
    let eligible = matching_passives(content, &initial, None);
    for _ in 0..RUN_SHOP_ARTIFACTS {
        let held_now: BTreeSet<&str> = held.iter().map(String::as_str).collect();
        let open: Vec<&RunPassiveDef> = eligible
            .iter()
            .filter(|p| !held_now.contains(p.id.as_str()))
            .copied()
            .collect();
        let Some(id) = rng.pick(&open).map(|p| p.id.clone()) else {
            break;
        };
        let price = passive_def(content, &id)
            .and_then(|p| p.tier)
            .map_or(0, |t| by(&RUN_ARTIFACT_PRICE, t));
        stock.push(RunShopItem {
            good: RunShopGood::Artifact { id: id.clone() },
            price,
            sold: false,
        });
        held.push(id);
    }
    stock
}

fn enter(state: &mut RunState, content: &RunContent, rng: &mut Rng) {
    let node = run_node(state).expect("enter follows a step").clone();
    state.stats.nodes_visited += 1;
    state.phase = match node.kind {
        kind if kind.is_fight() => RunPhase::Fight,
        RunNodeKind::Shop => RunPhase::Shop {
            stock: roll_shop(state, content, rng),
        },
        RunNodeKind::Campfire => RunPhase::Campfire,
        RunNodeKind::Event => {
            state.stats.events_seen += 1;
            RunPhase::Event {
                id: node.event.unwrap_or_default(),
            }
        }
        RunNodeKind::Chest => {
            earn(state, RUN_CHEST_COINS, RUN_CHEST_TICKETS);
            state.stats.chests_opened += 1;
            if rng.int(PERCENT) < RUN_CHEST_ARTIFACT_PERCENT
                && let Some(id) = random_artifact(content, &held_ids(state), None, rng)
            {
                gain_artifact(state, content, id);
            }
            RunPhase::Map
        }
        _ => {
            let open: Vec<String> = content
                .passives
                .iter()
                .filter(|p| p.kind == RunPassiveKind::Blessing && !state.blessings.contains(&p.id))
                .map(|p| p.id.clone())
                .collect();
            let offers: Vec<String> = rng.shuffle(&open).into_iter().take(RUN_SHRINE_OFFERS).collect();
            if offers.is_empty() {
                RunPhase::Map
            } else {
                RunPhase::Shrine { offers }
            }
        }
    };
}

struct FightReport {
    hp: i32,
    damage_dealt: i32,
    healing_done: i32,
    cards_drawn: i32,
    turns: i32,
}

/// A won fight: `RUN_WIN_MAX_HP` more max HP for the rest of the run, then HP refilled to the new max
/// ([[R3584000]]).
fn fight_won(state: &mut RunState, content: &RunContent, report: &FightReport, rng: &mut Rng) {
    let node = run_node(state).expect("a fight stands on a node").clone();
    let kind = node.kind;
    let max_before = run_max_hp(state, content);
    let final_hp = report.hp.max(1);
    let s = &mut state.stats;
    s.damage_taken += (max_before - final_hp).max(0);
    s.fights_won += 1;
    s.damage_dealt += report.damage_dealt;
    s.healing_done += report.healing_done;
    s.cards_drawn += report.cards_drawn;
    s.turns += report.turns;
    match kind {
        RunNodeKind::Elite => s.elites_won += 1,
        RunNodeKind::Ghost => s.ghosts_won += 1,
        RunNodeKind::MiniBoss => s.mini_bosses_won += 1,
        RunNodeKind::Boss => s.bosses_won += 1,
        _ => {}
    }
    state.max_hp_bonus += RUN_WIN_MAX_HP;
    state.hp = run_max_hp(state, content);
    let coins = RUN_COINS.of(kind)
        + passive_total(state, content, |e| match e {
            RunEffect::CoinsPerFight { n } => Some(n),
            _ => None,
        });
    let tickets = RUN_TICKETS.of(kind)
        + passive_total(state, content, |e| match e {
            RunEffect::TicketsPerFight { n } => Some(n),
            _ => None,
        });
    earn(state, coins, tickets);
    // R3286000: a drop held or none is replaced by a roll; a mini-boss's is of `RUN_MINI_BOSS_DROP_TIER`
    // or better, as its dealt drop is (§15.6).
    let least = (kind == RunNodeKind::MiniBoss).then_some(RUN_MINI_BOSS_DROP_TIER);
    let artifact = match node.artifact {
        Some(id) if !held_ids(state).contains(&id.as_str()) => Some(id),
        _ => roll_reward_artifact(state, content, kind, least, rng),
    };
    state.phase = RunPhase::Reward {
        artifact,
        packs: roll_packs(content, rng),
    };
}

fn after_rewards(state: &mut RunState) {
    state.phase = match run_node(state).map(|n| n.kind) {
        Some(RunNodeKind::MiniBoss) => RunPhase::ExtractCard,
        Some(RunNodeKind::Boss) => RunPhase::ExtractArtifact,
        _ => RunPhase::Map,
    };
}

fn apply(
    state: &mut RunState,
    content: &RunContent,
    action: &RunAction,
    rng: &mut Rng,
) -> Result<(), String> {
    if matches!(state.phase, RunPhase::Won | RunPhase::Dead) {
        return Err("the run is over".into());
    }
    if *action == RunAction::Abandon {
        state.phase = RunPhase::Dead;
        return Ok(());
    }
    match (state.phase.clone(), action) {
        (RunPhase::Map, RunAction::Go { col }) => {
            let row = state.row.map_or(0, |r| r + 1);
            if *col >= state.map.get(row).map_or(0, Vec::len) {
                return Err(format!("row {row} has no node {col}"));
            }
            if !run_next_cols(state).contains(col) {
                return Err("no path leads there from here".into());
            }
            state.row = Some(row);
            state.col = *col;
            enter(state, content, rng);
        }
        (
            RunPhase::Fight,
            RunAction::FightOver {
                won,
                hp,
                damage_dealt,
                healing_done,
                cards_drawn,
                turns,
            },
        ) => {
            if *damage_dealt < 0 {
                return Err(format!(
                    "a fight deals no fewer than 0 damage, not {damage_dealt}"
                ));
            }
            if *healing_done < 0 {
                return Err(format!("a fight heals no fewer than 0, not {healing_done}"));
            }
            if *cards_drawn < 0 {
                return Err(format!("a fight draws no fewer than 0 cards, not {cards_drawn}"));
            }
            if *turns < 0 {
                return Err(format!("a fight lasts no fewer than 0 turns, not {turns}"));
            }
            if *won {
                let report = FightReport {
                    hp: *hp,
                    damage_dealt: *damage_dealt,
                    healing_done: *healing_done,
                    cards_drawn: *cards_drawn,
                    turns: *turns,
                };
                fight_won(state, content, &report, rng);
            } else {
                state.stats.damage_taken += state.hp;
                state.stats.damage_dealt += damage_dealt;
                state.stats.healing_done += healing_done;
                state.stats.cards_drawn += cards_drawn;
                state.stats.turns += turns;
                state.hp = 0;
                state.phase = RunPhase::Dead;
            }
        }
        (
            RunPhase::Reward {
                artifact: Some(id),
                packs,
            },
            RunAction::TakeArtifact { take },
        ) => {
            if *take {
                gain_artifact(state, content, id);
            }
            state.phase = RunPhase::Reward {
                artifact: None,
                packs,
            };
        }
        (
            RunPhase::Reward {
                artifact: Some(_), ..
            },
            RunAction::OpenPack { .. },
        ) => {
            return Err("take or leave the relic first".into());
        }
        (
            RunPhase::Reward {
                artifact: None,
                packs,
            },
            RunAction::OpenPack { index },
        ) => {
            let kind = packs.get(*index).ok_or("no such pack")?;
            let cards = open_pack(state, content, kind, rng);
            let keep = keep_count(state, content, cards.len());
            state.phase = RunPhase::Pack { cards, keep };
        }
        (RunPhase::Pack { cards, keep }, RunAction::Keep { cards: kept }) => {
            let skip = passive_total(state, content, |e| match e {
                RunEffect::Skip { coins } => Some(coins),
                _ => None,
            });
            if kept.is_empty() && skip > 0 {
                earn(state, skip, 0);
                state.stats.packs_skipped += 1;
            } else {
                if kept.len() != keep {
                    return Err(format!("keep {keep} cards, not {}", kept.len()));
                }
                for (i, id) in kept.iter().enumerate() {
                    if !cards.contains(id) || kept[..i].contains(id) {
                        return Err(format!("{id} is not a card of the pack to keep"));
                    }
                }
                state.deck.extend(kept.iter().map(|id| RunCard {
                    id: id.clone(),
                    radiant: false,
                    buffs: 0,
                }));
                state.stats.cards_kept += i32::try_from(kept.len()).unwrap_or(0);
            }
            after_rewards(state);
        }
        (RunPhase::ExtractCard, RunAction::Extract { index }) => {
            if let Some(i) = index {
                if *i >= state.deck.len() || state.deck.len() == 1 {
                    return Err("no such card to extract".into());
                }
                let gone = state.deck.remove(*i);
                state.extracted_cards.push(gone.id);
            }
            state.phase = RunPhase::Map;
        }
        (RunPhase::ExtractArtifact, RunAction::Extract { index }) => {
            if let Some(i) = index {
                let id = state.artifacts.get(*i).ok_or("no such relic")?.id.clone();
                if passive_def(content, &id).is_some_and(|p| p.unobtainable) {
                    return Err(format!("{id} is a boss's own and cannot be extracted"));
                }
                with_max_hp(state, content, |s| {
                    s.artifacts.remove(*i);
                });
                state.extracted_artifacts.push(id);
            }
            state.phase = RunPhase::Won;
        }
        (RunPhase::Shop { mut stock }, RunAction::Buy { index }) => {
            let item = stock.get_mut(*index).ok_or("no such item")?;
            if item.sold {
                return Err("sold already".into());
            }
            if let RunShopGood::Card { id } = &item.good {
                if in_deck(state, id) {
                    return Err(format!("{id} is in the deck already"));
                }
                if deck_room(state) == 0 {
                    return Err(format!("the deck is full at {RUN_DECK_MAX} cards"));
                }
            }
            spend(state, Currency::Coins, discounted(state, content, item.price))?;
            item.sold = true;
            match item.good.clone() {
                RunShopGood::Card { id } => {
                    state.deck.push(RunCard {
                        id,
                        radiant: false,
                        buffs: 0,
                    });
                    state.stats.cards_bought += 1;
                }
                RunShopGood::Artifact { id } => gain_artifact(state, content, id),
            }
            state.phase = RunPhase::Shop { stock };
        }
        (RunPhase::Shop { .. }, RunAction::RemoveCard { index }) => {
            if *index >= state.deck.len() || state.deck.len() == 1 {
                return Err("no card to remove".into());
            }
            spend(
                state,
                Currency::Coins,
                discounted(state, content, RUN_REMOVE_PRICE),
            )?;
            state.deck.remove(*index);
            state.stats.cards_removed += 1;
        }
        (RunPhase::Shop { .. }, RunAction::MakeRadiant { index }) => {
            if state.deck.get(*index).is_some_and(|c| !c.radiant) {
                spend(state, Currency::Tickets, RUN_RADIANT_TICKETS)?;
            }
            make_radiant(state, *index)?;
        }
        (RunPhase::Shop { .. }, RunAction::Buff { index }) => {
            if state.deck.get(*index).is_some() {
                spend(state, Currency::Tickets, RUN_BUFF_TICKETS)?;
            }
            buff(state, *index)?;
        }
        (RunPhase::Shop { .. }, RunAction::LevelArtifact { index }) => {
            let level = state.artifacts.get(*index).ok_or("no such relic")?.level;
            if level >= RUN_ARTIFACT_LEVEL_MAX {
                return Err("that relic is at its highest level".into());
            }
            spend(state, Currency::Tickets, RUN_LEVEL_TICKETS * level)?;
            with_max_hp(state, content, |s| s.artifacts[*index].level += 1);
            state.stats.artifacts_leveled += 1;
        }
        (RunPhase::Shop { .. }, RunAction::Leave) => state.phase = RunPhase::Map,
        (RunPhase::Campfire, RunAction::GainMaxHp) => {
            with_max_hp(state, content, |s| s.max_hp_bonus += RUN_CAMPFIRE_MAX_HP);
            state.phase = RunPhase::Map;
        }
        (RunPhase::Campfire, RunAction::MakeRadiant { index }) => {
            make_radiant(state, *index)?;
            state.phase = RunPhase::Map;
        }
        (RunPhase::Campfire, RunAction::Buff { index }) => {
            buff(state, *index)?;
            state.phase = RunPhase::Map;
        }
        (RunPhase::Campfire, RunAction::RemoveCards { indices }) => {
            let mut picked = distinct(indices.iter().copied());
            if picked.len() != RUN_CAMPFIRE_REMOVE || indices.len() != RUN_CAMPFIRE_REMOVE {
                return Err(format!("remove {RUN_CAMPFIRE_REMOVE} different cards"));
            }
            if picked.iter().any(|i| *i >= state.deck.len()) || state.deck.len() <= RUN_CAMPFIRE_REMOVE {
                return Err("no such cards to remove".into());
            }
            picked.sort_unstable_by(|a, b| b.cmp(a));
            for i in picked {
                state.deck.remove(i);
            }
            state.stats.cards_removed += i32::try_from(RUN_CAMPFIRE_REMOVE).unwrap_or(0);
            state.phase = RunPhase::Map;
        }
        (RunPhase::Event { id }, RunAction::Choose { index }) => {
            let def = content
                .events
                .iter()
                .find(|e| e.id == id)
                .ok_or("no such event")?;
            let option = def.options.get(*index).ok_or("no such option")?;
            if run_max_hp(state, content) + option.max_hp < 1 {
                return Err("not enough max Health".into());
            }
            if state.coins + option.coins < 0 || state.tickets + option.tickets < 0 {
                return Err("not enough to pay".into());
            }
            let before = state.hp;
            with_max_hp(state, content, |s| s.max_hp_bonus += option.max_hp);
            state.stats.damage_taken += (before - state.hp).max(0);
            state.stats.healed += (state.hp - before).max(0);
            spend(state, Currency::Coins, (-option.coins).max(0))?;
            spend(state, Currency::Tickets, (-option.tickets).max(0))?;
            earn(state, option.coins.max(0), option.tickets.max(0));
            if option.card && deck_room(state) > 0 {
                let deck: BTreeSet<&str> = state.deck.iter().map(|c| c.id.as_str()).collect();
                let open = pool_outside_deck(content, &deck);
                if let Some(card) = rng.pick(&open) {
                    state.deck.push(RunCard {
                        id: card.id.clone(),
                        radiant: false,
                        buffs: 0,
                    });
                }
            }
            if option.artifact
                && let Some(id) = random_artifact(content, &held_ids(state), None, rng)
            {
                gain_artifact(state, content, id);
            }
            state.phase = RunPhase::Map;
        }
        (RunPhase::Shrine { offers }, RunAction::Bless { index }) => {
            if let Some(i) = index {
                let id = offers.get(*i).ok_or("no such blessing")?.clone();
                with_max_hp(state, content, |s| s.blessings.push(id));
                state.stats.blessings_taken += 1;
            }
            state.phase = RunPhase::Map;
        }
        (phase, action) => return Err(format!("{action:?} is not an answer to {phase:?}")),
    }
    Ok(())
}
