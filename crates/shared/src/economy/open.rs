//! The decisions around an opening (SPEC §14.3, §14.6; #1301, #1306, #3104), each
//! `decide(records, inputs, seed, now_ms) -> outcome`: the store's read, the host's seed and clock and the
//! pool and registry go in as plain records; the outcome is every write as data in write order, with the
//! client's answer and the log each row's `ref` carries (R1301003, R1306003). The server writes it to
//! Postgres under the account's lock and decides nothing; a Roblox script would write it to DataStores.
//!
//! - [`open_card_pack`]: pack spent, the roll ([`roll_opening`]), grants, pity counters and both token bars
//!   (R1298000, R1305000, R1339002).
//! - [`open_cosmetic_pack`]: pack spent, the roll ([`roll_cosmetic_pack`]), the Chase Shard bar's one and
//!   both token bars (R1306000, R1306002).
//!
//! Every draw is the roll's, from the seed in its documented order, so a replayed opening grants the same.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::config::CHASE_SHARD_PACKS;
use crate::cosmetics::{Cosmetic, OwnedCosmetics};
use crate::economy::bars::{BarState, BarsSettled, cosmetic_bar_points, settle_bars, slot_bar_points};
use crate::economy::cosmetic_pack::{
    CosmeticHoldings, CosmeticOpeningLog, CosmeticSlot, CosmeticSlotGrant, roll_cosmetic_pack,
};
use crate::economy::ledger::{AccountCounters, CardCopies, Cause, Counter, InventoryItem, LedgerGrant};
use crate::economy::math::PityCounters;
use crate::economy::roll::{
    Holdings, OpeningLog, PackKind, PoolCard, Slot, SlotGrant, credit_known_slots, roll_opening,
};
use jackioh_engine::wire::PrintedRarity;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "snake_case")]
pub enum RefusalReason {
    NoPackHeld,
    EmptyPool,
    /// The day's quest replaces are used up (R2210000).
    QuestSpent,
    QuestNotHeld,
    NoQuestLeft,
    QuestsFull,
}

/// A refusal is data (the host contract): the reason and the sentence a player reads.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct EconomyRefusal {
    pub reason: RefusalReason,
    pub message: String,
}

/// What the store read as a pack opens: packs of its kind, copies of each card, cosmetics, counters.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PackRecords {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub held: i64,
    #[cfg_attr(feature = "ts", ts(type = "{ [key in string]: number }"))]
    pub owned: IndexMap<String, i64>,
    pub cosmetics: OwnedCosmetics,
    pub counters: AccountCounters,
}

/// A card roll's inputs beyond the seed: the pack, its pool in catalog order (`pack_pool`), the registry and
/// the catalog version (logged so the opening replays, R1301003).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PackInputs {
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub pack: PackKind,
    pub pool: Vec<PoolCard>,
    pub registry: Vec<Cosmetic>,
    pub catalog: String,
}

/// A cosmetic roll's inputs beyond the seed: global pool, registry, catalog version (R1306003).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CosmeticPackInputs {
    pub pool: Vec<PoolCard>,
    pub registry: Vec<Cosmetic>,
    pub catalog: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PackOpening {
    pub pack: String,
    pub slots: Vec<Slot>,
    pub pity: PityCounters,
    pub bars: BarsSettled,
    pub grants: Vec<LedgerGrant>,
    /// Every row's `ref` (R1301003): the roll's inputs and result, which replays it.
    pub log: OpeningLog,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CosmeticPackOpening {
    pub slots: Vec<CosmeticSlot>,
    /// Chase Shard bar points found at the opening, so a client fills the bar to `shard_bar`.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub shard_before: i64,
    pub shard_bar: BarState,
    pub bars: BarsSettled,
    pub grants: Vec<LedgerGrant>,
    pub log: CosmeticOpeningLog,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at: i64,
}

fn no_pack_held(message: &str) -> EconomyRefusal {
    EconomyRefusal {
        reason: RefusalReason::NoPackHeld,
        message: message.to_string(),
    }
}

/// The cards `granted` unlocked, one copy per entry: copies added and quantity after, in first-seen order.
fn unlocked(owned: &IndexMap<String, i64>, granted: impl Iterator<Item = String>) -> Option<LedgerGrant> {
    let mut copies: IndexMap<String, i64> = IndexMap::new();
    for card_id in granted {
        *copies.entry(card_id).or_insert(0) += 1;
    }
    (!copies.is_empty()).then(|| LedgerGrant::Cards {
        cards: copies
            .into_iter()
            .map(|(card_id, delta)| CardCopies {
                quantity: owned.get(&card_id).copied().unwrap_or(0) + delta,
                card_id,
                delta,
            })
            .collect(),
    })
}

/// Each slot's cosmetic grants, in slot order: an account cosmetic (the global roll's, R1661001) on no card,
/// an out-of-order pull's lower levels first (R3015003).
fn slot_cosmetics(registry: &[Cosmetic], slots: &[Slot]) -> Vec<LedgerGrant> {
    let mut grants = Vec::new();
    for slot in slots {
        if let SlotGrant::Cosmetic {
            cosmetic_id, below, ..
        } = &slot.grant
        {
            let for_account = registry
                .iter()
                .any(|cosmetic| cosmetic.id == *cosmetic_id && !cosmetic.kind.is_per_card());
            for cosmetic_id in below.iter().chain([cosmetic_id]) {
                grants.push(LedgerGrant::Cosmetic {
                    card_id: (!for_account).then(|| slot.card_id.clone()),
                    cosmetic_id: cosmetic_id.clone(),
                });
            }
        }
    }
    grants
}

/// R7769025: one slot of a pack opened in a game (VG #98 ICE), as the engine recorded it: its card and the
/// rarity it rolled.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GameSlot {
    pub card_id: String,
    pub rarity: PrintedRarity,
}

/// R7769025: a game pack credit's `ref`: the match, the seed its duplicates drew from, the slots it credited
/// and the draws taken, which replays it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GamePackLog {
    pub match_id: String,
    pub seed: String,
    pub slots: Vec<GameSlot>,
    pub draws: u32,
}

/// R7769025: what a game's packs credit their winning opener.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GamePackCredit {
    pub slots: Vec<Slot>,
    pub bars: BarsSettled,
    pub grants: Vec<LedgerGrant>,
    pub log: GamePackLog,
}

/// R7769025, R7769026 (VG #98 ICE's "You keep them if you win the game"): the slots of the packs a player
/// opened in a ranked game they won, credited to their account as an opening credits its slots: a new card
/// unlocks a copy, a duplicate takes its cosmetic or goes to the bars ([`credit_known_slots`]), and every slot
/// adds its rolled rarity's bar points. No pack is spent, nothing is re-rolled, and the pity counters are
/// neither read nor moved (R7769026). `None` with no slot.
pub fn credit_game_packs(
    records: &PackRecords,
    registry: &[Cosmetic],
    match_id: &str,
    known: &[GameSlot],
    seed: &str,
) -> Option<GamePackCredit> {
    if known.is_empty() {
        return None;
    }
    let holdings = Holdings {
        owned: records.owned.clone(),
        cosmetics: records.cosmetics.cards.clone(),
        account_cosmetics: records.cosmetics.account.clone(),
        pity: PityCounters::default(),
    };
    let pairs: Vec<(String, PrintedRarity)> = known
        .iter()
        .map(|slot| (slot.card_id.clone(), slot.rarity))
        .collect();
    let (slots, draws) = credit_known_slots(&pairs, &holdings, registry, seed);
    let mut grants: Vec<LedgerGrant> = Vec::new();
    grants.extend(unlocked(
        &records.owned,
        slots
            .iter()
            .filter(|slot| slot.grant == SlotGrant::Card)
            .map(|slot| slot.card_id.clone()),
    ));
    grants.extend(slot_cosmetics(registry, &slots));
    let (bars, settled) = settle_bars(&records.counters, slot_bar_points(&slots));
    grants.extend(settled);
    Some(GamePackCredit {
        slots,
        bars,
        grants,
        log: GamePackLog {
            match_id: match_id.to_string(),
            seed: seed.to_string(),
            slots: known.to_vec(),
            draws,
        },
    })
}

/// §14.3: opens one unopened pack: the roll is [`roll_opening`] from `seed` over `records`' holdings. No pack
/// held or an empty pool is a refusal. An account cosmetic (the global roll's, R1661001) is on no card.
pub fn open_card_pack(
    records: &PackRecords,
    inputs: &PackInputs,
    seed: &str,
    now_ms: i64,
) -> Result<PackOpening, EconomyRefusal> {
    if records.held < 1 {
        return Err(no_pack_held("no unopened pack of that kind"));
    }
    let holdings = Holdings {
        owned: records.owned.clone(),
        cosmetics: records.cosmetics.cards.clone(),
        account_cosmetics: records.cosmetics.account.clone(),
        pity: records.counters.pity,
    };
    let opening =
        roll_opening(&inputs.pool, &holdings, &inputs.registry, seed).ok_or_else(|| EconomyRefusal {
            reason: RefusalReason::EmptyPool,
            message: format!("the {} pack's pool holds no card", inputs.pack.name()),
        })?;
    let log = OpeningLog::of(inputs.pack, &inputs.catalog, &inputs.registry, seed, &opening);

    let (item, key) = inputs.pack.inventory();
    let mut grants = vec![LedgerGrant::Inventory {
        item,
        key,
        delta: -1,
        cause: Cause::PackOpen,
        reference: None,
    }];
    grants.extend(unlocked(
        &records.owned,
        opening
            .slots
            .iter()
            .filter(|slot| slot.grant == SlotGrant::Card)
            .map(|slot| slot.card_id.clone()),
    ));
    grants.extend(slot_cosmetics(&inputs.registry, &opening.slots));
    let pity = records.counters.pity;
    for (counter, before, after) in [
        (Counter::PityEpic, pity.epic, opening.pity.epic),
        (Counter::PityLegendary, pity.legendary, opening.pity.legendary),
        (Counter::PityMythic, pity.mythic, opening.pity.mythic),
    ] {
        grants.extend(LedgerGrant::counter(
            counter,
            after as i64 - before as i64,
            Cause::PackOpen,
        ));
    }
    let (bars, settled) = settle_bars(&records.counters, slot_bar_points(&opening.slots));
    grants.extend(settled);
    Ok(PackOpening {
        pack: inputs.pack.name().to_string(),
        slots: opening.slots,
        pity: opening.pity,
        bars,
        grants,
        log,
        at: now_ms,
    })
}

/// §14.6: opens one unopened cosmetic pack: the roll is [`roll_cosmetic_pack`] from `seed`. A full Chase
/// Shard bar holds (R1306002); each full token bar pays its tokens, overflow kept (R1305000, R1306001). No
/// pack held is a refusal.
pub fn open_cosmetic_pack(
    records: &PackRecords,
    inputs: &CosmeticPackInputs,
    seed: &str,
    now_ms: i64,
) -> Result<CosmeticPackOpening, EconomyRefusal> {
    if records.held < 1 {
        return Err(no_pack_held("no unopened cosmetic pack"));
    }
    let holdings = CosmeticHoldings::of(records.owned.clone(), &records.cosmetics);
    let opening = roll_cosmetic_pack(&inputs.pool, &holdings, &inputs.registry, seed);
    let log = CosmeticOpeningLog::of(&inputs.catalog, &inputs.registry, seed, &opening);

    let mut grants = vec![LedgerGrant::Inventory {
        item: InventoryItem::CosmeticPack,
        key: String::new(),
        delta: -1,
        cause: Cause::PackOpen,
        reference: None,
    }];
    grants.extend(unlocked(
        &records.owned,
        opening.slots.iter().filter_map(|slot| match &slot.grant {
            CosmeticSlotGrant::Cosmetic {
                card_id: Some(card_id),
                card_granted: true,
                ..
            } => Some(card_id.clone()),
            _ => None,
        }),
    ));
    for slot in &opening.slots {
        if let CosmeticSlotGrant::Cosmetic {
            cosmetic_id,
            card_id,
            below,
            ..
        } = &slot.grant
        {
            for cosmetic_id in below.iter().chain([cosmetic_id]) {
                grants.push(LedgerGrant::Cosmetic {
                    card_id: card_id.clone(),
                    cosmetic_id: cosmetic_id.clone(),
                });
            }
        }
    }
    let shard_before = records.counters.chase_shard;
    let mut shard = shard_before;
    if shard < CHASE_SHARD_PACKS {
        grants.extend(LedgerGrant::counter(Counter::ChaseShardBar, 1, Cause::PackOpen));
        shard += 1;
    }
    // A slot's points are its rolled rarity's, not the one it fell to (R1306001, R1953000, R1999000).
    let slot_points = opening
        .slots
        .iter()
        .map(|slot| cosmetic_bar_points(slot.rarity))
        .collect();
    let (bars, settled) = settle_bars(&records.counters, slot_points);
    grants.extend(settled);
    Ok(CosmeticPackOpening {
        slots: opening.slots,
        shard_before,
        shard_bar: BarState {
            points: shard,
            size: CHASE_SHARD_PACKS,
        },
        bars,
        grants,
        log,
        at: now_ms,
    })
}
