//! The rows an economy outcome names (SPEC §14.11): the counters and inventory items an account holds and
//! the [`LedgerGrant`]s a decision answers, in store-write order. The store writes each beside its ledger
//! row and decides nothing (`crates/shared/README.md`, the host contract).

use serde::{Deserialize, Serialize};

use crate::economy::math::PityCounters;

/// What an inventory row counts (§14.3, §14.5, §14.6). A set's card pack is keyed by its set; the global
/// pack, cosmetic pack and card token by `""` (a rarity for a token); a cosmetic token by rarity.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "snake_case")]
pub enum InventoryItem {
    SetPack,
    GlobalPack,
    CosmeticPack,
    CardToken,
    CosmeticToken,
}

/// An account counter (§14.4–§14.6): pity per rarity, token bar points, the cosmetic cycle's steps and the
/// Chase Shard bar's packs opened.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "snake_case")]
pub enum Counter {
    PityEpic,
    PityLegendary,
    PityMythic,
    CardTokenBar,
    CosmeticTokenBar,
    CosmeticTokenCycle,
    ChaseShardBar,
}

impl Counter {
    pub fn is_pity(self) -> bool {
        matches!(
            self,
            Counter::PityEpic | Counter::PityLegendary | Counter::PityMythic
        )
    }
}

/// Why a grant was written (ledger reason): `PackOpen`, `TokenBar` (§14.5), `Dev` (§14.10), `Game` (§14.8),
/// `Quest` (§14.9), `Track` (§14.7).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "snake_case")]
pub enum Cause {
    PackOpen,
    TokenBar,
    Dev,
    Game,
    Quest,
    Track,
}

/// What an account's counters hold as an opening begins (§14.4–§14.6): pity (R1298000), token bars (§14.5),
/// the cosmetic cycle (R2728000) and the Chase Shard bar (§14.6). A counter never written is 0.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AccountCounters {
    pub pity: PityCounters,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub card_bar: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub cosmetic_bar: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub cosmetic_cycle: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub chase_shard: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CardCopies {
    pub card_id: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub delta: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub quantity: i64,
}

/// One change to an account's holdings, in store-write order: the holding's new value plus a ledger row
/// (§14.11) carrying the opening's log as `ref` and the outcome's `at`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum LedgerGrant {
    /// `delta` of `item` under `key` (a pack spent is -1); a store refuses a negative count.
    Inventory {
        item: InventoryItem,
        key: String,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        delta: i64,
        cause: Cause,
        /// The row's `ref` when not the outcome's own (a level reward names its match or quest).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        reference: Option<String>,
    },
    /// Cards the opening unlocked, to the collection: the quantities and their ledger's deltas.
    Cards { cards: Vec<CardCopies> },
    /// A cosmetic owned from now on, per card with `card_id` else on the account; a store refuses a repeat.
    Cosmetic {
        card_id: Option<String>,
        cosmetic_id: String,
    },
    Counter {
        counter: Counter,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        delta: i64,
        cause: Cause,
    },
    /// Jlore to the wallet (§14.1); never zero.
    Jlore {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        delta: i64,
        cause: Cause,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        reference: Option<String>,
    },
    /// XP, levels and claimed rewards added to one set track (§14.7), each signed.
    Track {
        set_id: String,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        xp: i64,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        levels: i64,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rewards: i64,
        cause: Cause,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        reference: Option<String>,
    },
    /// [[R3335001]]: XP and levels added to the Fleet track (§14.15), each signed.
    Fleet {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        xp: i64,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        levels: i64,
        cause: Cause,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        reference: Option<String>,
    },
    /// [[R3335001]]: a Fleet level's reward, an account cosmetic, ledger reason `track` (R3335002). If
    /// already owned (a dev fill, §14.10) the store writes no row.
    FleetReward {
        cosmetic_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        reference: Option<String>,
    },
    /// A held quest's change (§14.9). `at` dates it; an arrival is dated when it fell due (R1304000).
    Quest {
        quest_id: String,
        change: QuestChange,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        progress: i64,
        cause: Cause,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        reference: Option<String>,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        at: i64,
    },
    /// When the next quest falls due (`null`: none); a schedule, no ledger row.
    QuestDue {
        #[cfg_attr(feature = "ts", ts(type = "number | null"))]
        next_due_at: Option<i64>,
    },
}

impl LedgerGrant {
    pub fn counter(counter: Counter, delta: i64, cause: Cause) -> Option<LedgerGrant> {
        (delta != 0).then_some(LedgerGrant::Counter {
            counter,
            delta,
            cause,
        })
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "snake_case")]
pub enum QuestChange {
    Arrived,
    Progressed,
    Completed,
    Removed,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct SetTrack {
    pub set_id: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub xp: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub level: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub rewards_claimed: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct HeldQuest {
    pub quest_id: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub progress: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub arrived_at: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct QuestBook {
    pub held: Vec<HeldQuest>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub next_due_at: Option<i64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// R1298000: only pity counters may a pack key name; the other counters are kept once per account.
    #[test]
    fn r1298000_only_the_pity_counters_are_pity() {
        for (counter, pity) in [
            (Counter::PityEpic, true),
            (Counter::PityLegendary, true),
            (Counter::PityMythic, true),
            (Counter::CardTokenBar, false),
            (Counter::CosmeticTokenBar, false),
            (Counter::CosmeticTokenCycle, false),
            (Counter::ChaseShardBar, false),
        ] {
            assert_eq!(counter.is_pity(), pity, "{counter:?}");
        }
    }
}
