//! The economy's store (SPEC §14.11; migration 0045): every holding of §14 beside its append-only
//! ledger, over Postgres (`pg` below) or the in-memory fake (`fake` below, `FakeTables::economy`). Also
//! here, with no holding and no ledger: practice seeds (§14.8) and their claims, idempotency keys (swept
//! after `IDEMPOTENCY_KEY_TTL_HOURS`), news claims, practice claim counts and card proficiency.
//!
//! Each store method is a `Tx` method `economy_<table>_<verb>` dispatching to `pg::<name>` or
//! `fake::<name>`, as in `duos::store`. A grant writes its holding and ledger row together, in the
//! caller's transaction; one the holding cannot take answers `None` or `false`, writing nothing (§14.1,
//! §14.5); one the schema's checks refuse is refused here first, as `StoreError::Other("economy: …")`.
//! Lists come in their key's byte order (`collate "C"`), zero counts included; ledgers oldest first.

use std::collections::HashSet;

use indexmap::IndexSet;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use jackioh_engine::config::Difficulty;
use jackioh_engine::wire::PrintedRarity;
use jackioh_engine::{Action, FormatPick, LastBoardEntry, LeanPick, PlayerId};

use crate::config::{
    FLEET_TRACK_LEVELS, PLAYER_SETTINGS_TEXT_MAX_LENGTH, PROFICIENCY_LEVELS, SET_TRACK_FIRST_LEVEL,
};
use crate::cosmetics::CosmeticRarity;
use crate::db::store::{PlayerSettingsRow, StoreError, StoreResult, Tx};
use crate::economy::practice::{ClaimBucket, ClaimedResult};

// The rows an opening names and the cosmetics an account owns are `jackioh-shared`'s: the pure economy
// decides over them, the store keeps them.
pub use jackioh_shared::cosmetics::{CardCosmetic, FullArtPick, OwnedCosmetics};
pub use jackioh_shared::economy::fleet::FleetTrack;
pub use jackioh_shared::economy::ledger::{
    Counter, HeldQuest, InventoryItem, QuestBook, QuestChange, SetTrack,
};

// The literals

/// Why a Jlore row was written (§14.11; `jlore_grants.reason`): a game's, a quest's or a track level's
/// pay (§14.7–§14.9), a pack bought (§14.3), a dev grant or clear (§14.10), the launch's reset (§14.12),
/// a news reward claimed (§14.13) or a cosmetic or bundle bought by name (§14.6).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JloreReason {
    Game,
    Quest,
    Track,
    PackPurchase,
    Dev,
    /// R1310002: migration 0050's reset of every account's economy; no server path writes it.
    Launch,
    /// R2875000: a news entry's reward claimed (§14.13), its `ref` the entry's id.
    News,
    /// R10042001, R10042002: a featured cosmetic or a hero bundle bought by name (§14.6), its `ref` the
    /// cosmetic's or the bundle's id.
    Shop,
}

/// Why a row of every other economy ledger was written (§14.11): the Jlore reasons, a pack opened
/// (§14.3), a token bar paying or a token redeemed (§14.5), the Chase Shard bar buying (§14.6), the
/// launch's reset (§14.12), reaching Jlorious (R2755000), a news reward claimed (§14.13) and a
/// cosmetic bought by name (§14.6).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EconomyReason {
    Game,
    Quest,
    Track,
    PackPurchase,
    PackOpen,
    TokenBar,
    TokenRedeem,
    ChaseShard,
    Dev,
    /// Migration 0050's economy reset (R1310002) and 0057's portrait grant (R1827000); no server path
    /// writes it.
    Launch,
    /// R2755000: the Jlorious card back, from the rated game that left its person Jlorious, or from
    /// migration 0074 for each person who had held it before.
    Jlorious,
    /// R2875000: a news entry's reward claimed (§14.13), its `ref` the entry's id.
    News,
    /// R10042001, R10042002: a cosmetic bought by name or in a bundle (§14.6), its `ref` the cosmetic's or
    /// the bundle's id.
    Shop,
}

fn literal<T: Serialize>(value: &T) -> Result<String, StoreError> {
    match serde_json::to_value(value)? {
        serde_json::Value::String(text) => Ok(text),
        other => Err(StoreError::Other(format!("economy: {other} is not a literal"))),
    }
}

fn from_literal<T: DeserializeOwned>(text: String) -> Result<T, StoreError> {
    Ok(serde_json::from_value(serde_json::Value::String(text))?)
}

// The rows

/// One row of `public.inventory`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InventoryEntry {
    pub item: InventoryItem,
    pub key: String,
    pub count: i64,
}

/// One row of `public.economy_counters`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CounterEntry {
    pub counter: Counter,
    /// `""` but on a pity counter kept per kind of pack.
    pub pack: String,
    pub value: i64,
}

/// R1834000: a card's own picks and what it wears of its own, which the loadout visibility rule reads
/// and a match's frozen loadouts hold.
pub use jackioh_shared::loadout::CardPicks;

/// R1834005: how many people own a cosmetic (on its card for a per-card one, else on the account) and
/// when one was first granted it, which the bots' wardrobes are drawn from; a ladder bot's profile is
/// never counted.
pub use jackioh_shared::bots::cosmetics::CosmeticOwners;

/// The human's deck of a practice game (§9.9) as its seed was issued: a list of card ids (a preset's or
/// a saved deck's), or the random deck dealt from its seed, leaning on `lean` (R1372).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PracticeDeck {
    Cards {
        cards: Vec<String>,
    },
    Random {
        lean: Option<LeanPick>,
        /// R6372000: absent, All sets.
        #[serde(default, skip_serializing_if = "FormatPick::is_all")]
        format: FormatPick,
    },
    /// R10376000: none: the game is Jlore Jlards (§19), which deals its own.
    Jlards {
        /// R10807001: its complexity level; absent, the whole mode.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        complexity: Option<u8>,
    },
}

impl PracticeDeck {
    pub fn is_jlards(&self) -> bool {
        matches!(self, PracticeDeck::Jlards { .. })
    }
}

/// A practice game's setup as its seed was issued: what a claim's log is folded from, with the seed.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PracticeSetup {
    /// The AI's tier, whose handicap the AI's seat plays under (R180).
    pub difficulty: Difficulty,
    /// The seat the human began in; the AI began in the other (R677).
    pub human_seat: PlayerId,
    pub deck: PracticeDeck,
    /// The human's last board, the server's (R1303003); empty for none.
    pub last_board: Vec<LastBoardEntry>,
    /// The catalog the game is played on (R767000).
    pub catalog_version: String,
}

/// A practice claim as sent (R2422000; `practice_seeds.claim`): the result it says the human had and
/// the game's log, kept with its seed from the burn until it settles.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PracticeClaim {
    pub result: ClaimedResult,
    pub log: Vec<Action>,
}

/// How a practice claim settled (R2422000; `practice_seeds.settled`): paid, or refused by its check.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PracticeOutcome {
    Paid,
    Refused,
}

/// A practice claim's mark (R2422000; `practice_seeds.settled`, `settled_at`, `answer`): how and when it
/// settled, and what it answered.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PracticeSettled {
    pub outcome: PracticeOutcome,
    pub at: i64,
    /// R9566000: the body the claim answered with, for the claim sent again; `None` from before migration
    /// 0135.
    #[serde(default)]
    pub answer: Option<serde_json::Value>,
}

/// One row of `public.practice_seeds`: a seed issued for a practice game and when it was claimed
/// (R1303001), with the claim kept until it settles and the mark it settled with (R2422000).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PracticeSeed {
    pub seed: String,
    pub profile_id: String,
    pub setup: PracticeSetup,
    pub issued_at: i64,
    pub claimed_at: Option<i64>,
    /// The claim that burned the seed, until it settles (`None` before the burn, after the settle, or
    /// from before migration 0071).
    #[serde(default)]
    pub claim: Option<PracticeClaim>,
    /// The claim's mark, once it settled.
    #[serde(default)]
    pub settled: Option<PracticeSettled>,
}

/// One row of `public.practice_claim_counts`: the practice claims that ended on a UTC day (`YYYY-MM-DD`)
/// in one bucket (`outcome`, a `ClaimBucket::name`). Aggregates alone: no account, seed or log.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PracticeClaimCount {
    pub day: String,
    pub outcome: String,
    pub count: i64,
}

/// One row of `public.idempotency_keys` (R2124000): a spend's key under its account, the route, the
/// keyed hash of the body it came with, and the answer it committed.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct IdempotencyRow {
    pub profile_id: String,
    /// A UUID, hyphenated and lower case.
    pub key: String,
    pub route: String,
    /// 64 lower-case hex digits.
    pub body_hash: String,
    /// A 2xx status.
    pub status: i64,
    pub body: serde_json::Value,
    pub created_at: i64,
}

/// R2875000: one row of `public.news_claims`: the account claimed the entry's reward at `claimed_at`.
/// Its key (`profile_id`, `news_id`) makes a claim once.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NewsClaim {
    pub profile_id: String,
    /// The entry's id, a slug (`economy::news`).
    pub news_id: String,
    pub claimed_at: i64,
}

/// R3013000: one row of `public.card_proficiency`: the account's plays of the card from hand in games
/// that pay rewards, the level reached (§14.14) and the stamp it wears, one its level unlocked
/// (R3013001), from which `jackioh-shared` decides the stamps a seat wears.
pub use jackioh_shared::loadout::CardProficiency;

// The ledgers' rows. Each says why (`reason`), what it was for (`reference`, the `ref` column), and
// whether a dev tool wrote it (`dev`, §14.10).

/// One row of `public.jlore_grants`: `delta` Jlore.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct JloreGrant {
    pub profile_id: String,
    pub delta: i64,
    pub reason: JloreReason,
    pub reference: Option<String>,
    pub dev: bool,
    pub at: i64,
}

/// What a profile's `game` Jlore rows over a stretch of time add up to (R1483000), for the daily cap:
/// the whole stretch, and the share one reference (a match) wrote.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameJloreTotals {
    pub day: i64,
    pub reference: i64,
}

/// One row of `public.inventory_grants`: `delta` of an item under its key.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InventoryGrant {
    pub profile_id: String,
    pub item: InventoryItem,
    pub key: String,
    pub delta: i64,
    pub reason: EconomyReason,
    pub reference: Option<String>,
    pub dev: bool,
    pub at: i64,
}

/// One row of `public.economy_counter_grants`: `delta` on a counter.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CounterGrant {
    pub profile_id: String,
    pub counter: Counter,
    pub pack: String,
    pub delta: i64,
    pub reason: EconomyReason,
    pub reference: Option<String>,
    pub dev: bool,
    pub at: i64,
}

/// One row of `public.set_track_grants`: the XP, levels and rewards paid a track gained, each
/// signed, at least one not zero.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TrackGrant {
    pub profile_id: String,
    pub set_id: String,
    pub xp: i64,
    pub levels: i64,
    pub rewards: i64,
    pub reason: EconomyReason,
    pub reference: Option<String>,
    pub dev: bool,
    pub at: i64,
}

/// What the games of several accounts pay at once: the rows of three ledgers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Payouts {
    pub jlore: Vec<JloreGrant>,
    pub items: Vec<InventoryGrant>,
    pub tracks: Vec<TrackGrant>,
}

/// R3335001: one row of `public.fleet_track_grants`: the XP and levels the account's Fleet track gained
/// (§14.15), each signed, at least one not zero; its reason `game` or `dev`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FleetGrant {
    pub profile_id: String,
    pub xp: i64,
    pub levels: i64,
    pub reason: EconomyReason,
    pub reference: Option<String>,
    pub dev: bool,
    pub at: i64,
}

/// R3335001: one row of `public.fleet_tracks`: the account's Fleet XP and the level it reached.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FleetRow {
    pub xp: i64,
    pub level: i64,
}

/// One row of `public.quest_grants`: a quest's change, and the progress it made when it progressed
/// (else 0).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QuestGrant {
    pub profile_id: String,
    pub quest_id: String,
    pub change: QuestChange,
    pub progress: i64,
    pub reason: EconomyReason,
    pub reference: Option<String>,
    pub dev: bool,
    pub at: i64,
}

/// One row of `public.cosmetic_grants`: a cosmetic owned (+1) or cleared (−1), on `card_id`, or on the
/// account when that is `None`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CosmeticGrant {
    pub profile_id: String,
    pub card_id: Option<String>,
    pub cosmetic_id: String,
    pub delta: i64,
    pub reason: EconomyReason,
    pub reference: Option<String>,
    pub dev: bool,
    pub at: i64,
}

/// An account's whole economy ledger, each table's rows oldest first.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EconomyLedger {
    pub jlore: Vec<JloreGrant>,
    pub inventory: Vec<InventoryGrant>,
    pub counters: Vec<CounterGrant>,
    pub tracks: Vec<TrackGrant>,
    pub quests: Vec<QuestGrant>,
    pub cosmetics: Vec<CosmeticGrant>,
    /// R3335001: the Fleet track's rows.
    #[serde(default)]
    pub fleet: Vec<FleetGrant>,
}

/// The fake's tables (`FakeTables::economy`): each state table as `(profile_id, row)` pairs, each
/// ledger in the order it was written.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EconomyTables {
    pub wallets: Vec<(String, i64)>,
    pub inventory: Vec<(String, InventoryEntry)>,
    pub counters: Vec<(String, CounterEntry)>,
    pub tracks: Vec<(String, SetTrack)>,
    pub held_quests: Vec<(String, HeldQuest)>,
    pub quest_schedules: Vec<(String, Option<i64>)>,
    /// `(profile_id, card_id, cosmetic_id)`, a set so that a grant or a clear finds its row without
    /// reading the others.
    pub card_cosmetics: IndexSet<(String, String, String)>,
    pub account_cosmetics: Vec<(String, String)>,
    pub jlore_grants: Vec<JloreGrant>,
    pub inventory_grants: Vec<InventoryGrant>,
    pub counter_grants: Vec<CounterGrant>,
    pub track_grants: Vec<TrackGrant>,
    pub quest_grants: Vec<QuestGrant>,
    pub cosmetic_grants: Vec<CosmeticGrant>,
    /// In the order issued.
    pub practice_seeds: Vec<PracticeSeed>,
    /// One per day and outcome.
    pub practice_claim_counts: Vec<PracticeClaimCount>,
    /// R1834000: one per profile and card.
    pub card_picks: Vec<(String, CardPicks)>,
    /// R2124000: one per profile and key.
    pub idempotency_keys: Vec<IdempotencyRow>,
    /// R2875000: one per profile and entry.
    pub news_claims: Vec<NewsClaim>,
    /// R3013000: one per profile and card.
    pub card_proficiency: Vec<(String, CardProficiency)>,
    /// R3335001: one per profile, and their ledger.
    pub fleet_tracks: Vec<(String, FleetRow)>,
    pub fleet_grants: Vec<FleetGrant>,
}

// What both stores refuse alike: migration 0045's checks

fn refused(why: String) -> StoreError {
    StoreError::Other(format!("economy: {why}"))
}

/// `<ledger>_dev_check`: a `dev` reason is always marked `dev`.
fn check_dev(is_dev_reason: bool, dev: bool) -> Result<(), StoreError> {
    if is_dev_reason && !dev {
        return Err(refused("a dev reason needs the dev mark (§14.10)".to_string()));
    }
    Ok(())
}

/// `delta <> 0`: a ledger row records a change.
fn check_delta(delta: i64) -> Result<(), StoreError> {
    if delta == 0 {
        return Err(refused("a grant of 0 changes nothing".to_string()));
    }
    Ok(())
}

/// `inventory_key_check`: the key each item takes. A card token's rarity key is a card's, a
/// cosmetic token's a cosmetic's (R1333000); both scales spell their rarities alike.
fn check_inventory_key(item: InventoryItem, key: &str) -> Result<(), StoreError> {
    let fits = match item {
        InventoryItem::SetPack => !key.is_empty(),
        InventoryItem::GlobalPack | InventoryItem::CosmeticPack => key.is_empty(),
        InventoryItem::CardToken => key.is_empty() || key.parse::<PrintedRarity>().is_ok(),
        InventoryItem::CosmeticToken => CosmeticRarity::named(key).is_some(),
    };
    if !fits {
        return Err(refused(format!("{item:?} takes no key {key:?}")));
    }
    Ok(())
}

fn check_jlore(grant: &JloreGrant) -> Result<(), StoreError> {
    check_delta(grant.delta)?;
    check_dev(grant.reason == JloreReason::Dev, grant.dev)
}

fn check_inventory(grant: &InventoryGrant) -> Result<(), StoreError> {
    check_delta(grant.delta)?;
    check_dev(grant.reason == EconomyReason::Dev, grant.dev)?;
    check_inventory_key(grant.item, &grant.key)
}

/// R3191000: a batch of grants is a payout to one account: every grant adds, so no balance can fall
/// short and none is refused partway, and all name the first one's account.
fn check_payout<'g>(owners: impl IntoIterator<Item = (&'g str, i64)>) -> Result<(), StoreError> {
    let mut first = None;
    for (owner, delta) in owners {
        if delta < 0 {
            return Err(refused(format!(
                "a batch grant only adds, not {delta}; a spend goes one grant at a time"
            )));
        }
        if *first.get_or_insert(owner) != owner {
            return Err(refused("a batch grant pays one account".to_string()));
        }
    }
    Ok(())
}

/// R3212000: a batch that spends as well as pays (an Open all's writes) is still one account's: every
/// grant names the first one's account.
fn check_one_account<'g>(owners: impl IntoIterator<Item = &'g str>) -> Result<(), StoreError> {
    let mut first = None;
    for owner in owners {
        if *first.get_or_insert(owner) != owner {
            return Err(refused("a batch grant pays one account".to_string()));
        }
    }
    Ok(())
}

fn check_counter(grant: &CounterGrant) -> Result<(), StoreError> {
    check_delta(grant.delta)?;
    check_dev(grant.reason == EconomyReason::Dev, grant.dev)?;
    // `economy_counters_pack_check`.
    if !grant.counter.is_pity() && !grant.pack.is_empty() {
        return Err(refused(format!(
            "{:?} is kept per account, not per pack {:?}",
            grant.counter, grant.pack
        )));
    }
    Ok(())
}

fn check_track(grant: &TrackGrant) -> Result<(), StoreError> {
    // `set_track_grants_change_check`.
    if grant.xp == 0 && grant.levels == 0 && grant.rewards == 0 {
        return Err(refused("a track grant of nothing changes nothing".to_string()));
    }
    check_dev(grant.reason == EconomyReason::Dev, grant.dev)
}

fn check_fleet(grant: &FleetGrant) -> Result<(), StoreError> {
    // `fleet_track_grants_change_check` and `fleet_track_grants_reason_check`.
    if grant.xp == 0 && grant.levels == 0 {
        return Err(refused("a Fleet grant of nothing changes nothing".to_string()));
    }
    if !matches!(grant.reason, EconomyReason::Game | EconomyReason::Dev) {
        return Err(refused(format!(
            "a Fleet grant's reason is game or dev, not {:?}",
            grant.reason
        )));
    }
    check_dev(grant.reason == EconomyReason::Dev, grant.dev)
}

/// R3335001: the Fleet track `grant` leaves, from `held` (no row is level 0 with no XP): `None` when
/// that is no track (XP or level below 0, a level past `FLEET_TRACK_LEVELS`), or a sum overflows.
fn fleet_after(held: Option<FleetRow>, grant: &FleetGrant) -> Option<FleetRow> {
    let held = held.unwrap_or_default();
    let next = FleetRow {
        xp: held.xp.checked_add(grant.xp)?,
        level: held.level.checked_add(grant.levels)?,
    };
    let holds = next.xp >= 0 && (0..=i64::from(FLEET_TRACK_LEVELS)).contains(&next.level);
    holds.then_some(next)
}

fn check_quest(grant: &QuestGrant) -> Result<(), StoreError> {
    // `quest_grants_progress_check`: progress is made by progressing, and only so.
    if (grant.change == QuestChange::Progressed) != (grant.progress != 0) {
        return Err(refused(format!(
            "a quest {:?} with progress {}",
            grant.change, grant.progress
        )));
    }
    check_dev(grant.reason == EconomyReason::Dev, grant.dev)
}

fn check_cosmetic(grant: &CosmeticGrant) -> Result<(), StoreError> {
    // `cosmetic_grants.delta in (-1, 1)`: a cosmetic is owned or it is not.
    if grant.delta != 1 && grant.delta != -1 {
        return Err(refused(format!(
            "a cosmetic grant of {}, not 1 or -1",
            grant.delta
        )));
    }
    check_dev(grant.reason == EconomyReason::Dev, grant.dev)
}

/// R3212000: what a batch of cosmetics must hold: every grant of `delta`, for one account, and no
/// cosmetic listed twice on one card (or twice on the account).
fn check_cosmetic_batch(grants: &[CosmeticGrant], delta: i64) -> Result<(), StoreError> {
    let mut listed = HashSet::with_capacity(grants.len());
    for grant in grants {
        check_cosmetic(grant)?;
        if grant.delta != delta {
            return Err(refused(format!(
                "a batch of cosmetics of {delta} holds no {}",
                grant.delta
            )));
        }
        if !listed.insert((grant.card_id.as_deref(), grant.cosmetic_id.as_str())) {
            return Err(refused(format!(
                "{} on {:?} is listed twice",
                grant.cosmetic_id, grant.card_id
            )));
        }
    }
    check_one_account(grants.iter().map(|grant| grant.profile_id.as_str()))
}

/// Migration 0067's `status between 200 and 299`: only a success is kept.
const IDEMPOTENCY_STATUSES: std::ops::RangeInclusive<i64> = 200..=299;

/// Migration 0067's `body_hash ~ '^[0-9a-f]{64}$'`: a SHA-256 in hex.
const IDEMPOTENCY_BODY_HASH_DIGITS: usize = 64;

fn check_idempotency(row: &IdempotencyRow) -> Result<(), StoreError> {
    if !IDEMPOTENCY_STATUSES.contains(&row.status) {
        return Err(refused(format!(
            "an idempotency key keeps a 2xx answer, not {}",
            row.status
        )));
    }
    let hex = row.body_hash.len() == IDEMPOTENCY_BODY_HASH_DIGITS
        && row
            .body_hash
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
    if !hex {
        return Err(refused(format!(
            "an idempotency key's body hash is 64 lower-case hex digits, not {:?}",
            row.body_hash
        )));
    }
    Ok(())
}

/// The track `grant` leaves, from `held` (a track not yet written is at its first level, no XP, nothing
/// paid): `None` when that is no track (XP below 0, a level below the first, or rewards paid below 0 or
/// past the level reached), or a sum overflows.
fn track_after(held: Option<&SetTrack>, grant: &TrackGrant) -> Option<SetTrack> {
    let (xp, level, rewards_claimed) = match held {
        Some(track) => (track.xp, track.level, track.rewards_claimed),
        None => (0, SET_TRACK_FIRST_LEVEL, 0),
    };
    let next = SetTrack {
        set_id: grant.set_id.clone(),
        xp: xp.checked_add(grant.xp)?,
        level: level.checked_add(grant.levels)?,
        rewards_claimed: rewards_claimed.checked_add(grant.rewards)?,
    };
    let holds = next.xp >= 0
        && next.level >= SET_TRACK_FIRST_LEVEL
        && (0..=next.level).contains(&next.rewards_claimed);
    holds.then_some(next)
}

/// A count after `delta`: `None` below 0, or on overflow.
fn count_after(held: Option<i64>, delta: i64) -> Option<i64> {
    held.unwrap_or(0).checked_add(delta).filter(|count| *count >= 0)
}

/// R3013001: a stamp a card can wear, `1..=PROFICIENCY_LEVELS`, level n's stamp being n.
fn is_stamp(stamp: i64) -> bool {
    usize::try_from(stamp).is_ok_and(|stamp| (1..=PROFICIENCY_LEVELS).contains(&stamp))
}

/// Migration 0081's checks of a row's card and counts, and the curve's top (R3013000): a slug of a
/// settings text's length, at least one play, and a level of the curve.
fn check_proficiency(row: &CardProficiency) -> Result<(), StoreError> {
    if !crate::cosmetics::is_slug(&row.card_id) || row.card_id.len() > PLAYER_SETTINGS_TEXT_MAX_LENGTH {
        return Err(refused(format!("a card id is a slug, not {:?}", row.card_id)));
    }
    if row.plays <= 0 {
        return Err(refused(format!(
            "a card's proficiency counts at least one play, not {}",
            row.plays
        )));
    }
    if !usize::try_from(row.level).is_ok_and(|level| level <= PROFICIENCY_LEVELS) {
        return Err(refused(format!(
            "a proficiency level is 0 to {PROFICIENCY_LEVELS}, not {}",
            row.level
        )));
    }
    Ok(())
}

// The store methods

/// R9962000: what an account owns and wears, as [`crate::loadout::freeze_lobby`] reads it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wardrobe {
    pub owned: OwnedCosmetics,
    pub settings: Option<PlayerSettingsRow>,
    pub cards: Vec<CardPicks>,
}

macro_rules! economy_dispatch {
    ($self:ident, $name:ident ( $($arg:expr),* $(,)? )) => {
        match $self {
            Tx::Pg(t) => pg::$name(t, $($arg),*).await,
            Tx::Fake(f) => fake::$name(f, $($arg),*),
        }
    };
}

impl Tx<'_> {
    /// §14.1: the account's Jlore; 0 before its first grant.
    pub async fn economy_jlore_get(&mut self, profile_id: &str) -> StoreResult<i64> {
        economy_dispatch!(self, jlore_get(profile_id))
    }

    /// §14.1: adds `delta` Jlore and writes its ledger row. The new balance, or `None` for a spend
    /// the wallet cannot cover.
    pub async fn economy_jlore_grant(&mut self, grant: &JloreGrant) -> StoreResult<Option<i64>> {
        check_jlore(grant)?;
        economy_dispatch!(self, jlore_grant(grant))
    }

    /// R3191000: [`Tx::economy_jlore_grant`] for a payout to one account, every delta above 0: the
    /// wallet moves by their sum and each grant writes its own ledger row, in one statement.
    pub async fn economy_jlore_grant_all(&mut self, grants: &[JloreGrant]) -> StoreResult<()> {
        for grant in grants {
            check_jlore(grant)?;
        }
        check_payout(
            grants
                .iter()
                .map(|grant| (grant.profile_id.as_str(), grant.delta)),
        )?;
        if grants.is_empty() {
            return Ok(());
        }
        economy_dispatch!(self, jlore_grant_all(grants))
    }

    /// R1483000: the profile's `game` Jlore with `at` in `[from, until)` (ms), and the share under
    /// `reference`. Read under the account's economy lock, so the sum is the one a payout adds to.
    pub async fn economy_game_jlore_totals(
        &mut self,
        profile_id: &str,
        from: i64,
        until: i64,
        reference: &str,
    ) -> StoreResult<GameJloreTotals> {
        economy_dispatch!(self, game_jlore_totals(profile_id, from, until, reference))
    }

    pub async fn economy_game_jlore_totals_many(
        &mut self,
        profile_ids: &[&str],
        from: i64,
        until: i64,
        reference: &str,
    ) -> StoreResult<Vec<GameJloreTotals>> {
        if profile_ids.is_empty() {
            return Ok(Vec::new());
        }
        economy_dispatch!(self, game_jlore_totals_many(profile_ids, from, until, reference))
    }

    /// §14.3, §14.5, §14.6: the account's packs and tokens, by item and key.
    pub async fn economy_inventory_get(&mut self, profile_id: &str) -> StoreResult<Vec<InventoryEntry>> {
        economy_dispatch!(self, inventory_get(profile_id))
    }

    /// Adds `delta` of an item and writes its ledger row. The new count, or `None` when the account
    /// holds fewer than it spends.
    pub async fn economy_inventory_grant(&mut self, grant: &InventoryGrant) -> StoreResult<Option<i64>> {
        check_inventory(grant)?;
        economy_dispatch!(self, inventory_grant(grant))
    }

    /// R3191000: [`Tx::economy_jlore_grant_all`] over the inventory, each item and key moving by its
    /// grants' sum.
    pub async fn economy_inventory_grant_all(&mut self, grants: &[InventoryGrant]) -> StoreResult<()> {
        for grant in grants {
            check_inventory(grant)?;
        }
        check_payout(
            grants
                .iter()
                .map(|grant| (grant.profile_id.as_str(), grant.delta)),
        )?;
        if grants.is_empty() {
            return Ok(());
        }
        economy_dispatch!(self, inventory_grant_all(grants))
    }

    /// R3212000: [`Tx::economy_inventory_grant`] of several grants to one account, spends among them,
    /// in one statement, each writing its ledger row in order. False when a grant would take its count
    /// below 0 where it falls in that order, as one at a time would refuse it.
    pub async fn economy_inventory_write_all(&mut self, grants: &[InventoryGrant]) -> StoreResult<bool> {
        for grant in grants {
            check_inventory(grant)?;
        }
        check_one_account(grants.iter().map(|grant| grant.profile_id.as_str()))?;
        if grants.is_empty() {
            return Ok(true);
        }
        economy_dispatch!(self, inventory_write_all(grants))
    }

    /// §14.4–§14.6: the account's counters, by counter and pack.
    pub async fn economy_counters_get(&mut self, profile_id: &str) -> StoreResult<Vec<CounterEntry>> {
        economy_dispatch!(self, counters_get(profile_id))
    }

    /// Adds `delta` to a counter and writes its ledger row. The new value, or `None` below 0.
    pub async fn economy_counters_grant(&mut self, grant: &CounterGrant) -> StoreResult<Option<i64>> {
        check_counter(grant)?;
        economy_dispatch!(self, counters_grant(grant))
    }

    /// R3212000: [`Tx::economy_inventory_write_all`] over the counters.
    pub async fn economy_counters_write_all(&mut self, grants: &[CounterGrant]) -> StoreResult<bool> {
        for grant in grants {
            check_counter(grant)?;
        }
        check_one_account(grants.iter().map(|grant| grant.profile_id.as_str()))?;
        if grants.is_empty() {
            return Ok(true);
        }
        economy_dispatch!(self, counters_write_all(grants))
    }

    /// §14.7: the account's set tracks, by set; a track not yet written has no row.
    pub async fn economy_tracks_get(&mut self, profile_id: &str) -> StoreResult<Vec<SetTrack>> {
        economy_dispatch!(self, tracks_get(profile_id))
    }

    /// Adds a grant's XP, levels and rewards paid to a track and writes its ledger row. The track
    /// after it, or `None` when that would be no track (`track_after`).
    pub async fn economy_tracks_grant(&mut self, grant: &TrackGrant) -> StoreResult<Option<SetTrack>> {
        check_track(grant)?;
        economy_dispatch!(self, tracks_grant(grant))
    }

    /// R3335001: the account's Fleet track (§14.15), no row being level 0 with no XP, and its `game`
    /// XP with `at` in `[from, until)` (ms), the day a payout is held to. Read under the account's
    /// economy lock, so the sum is the one a payout adds to.
    pub async fn economy_fleet_get(
        &mut self,
        profile_id: &str,
        from: i64,
        until: i64,
    ) -> StoreResult<FleetTrack> {
        economy_dispatch!(self, fleet_get(profile_id, from, until))
    }

    /// R3335001: adds a grant's XP and levels to the account's Fleet track and writes its ledger row.
    /// False when that would be no track (`fleet_after`).
    pub async fn economy_fleet_grant(&mut self, grant: &FleetGrant) -> StoreResult<bool> {
        check_fleet(grant)?;
        economy_dispatch!(self, fleet_grant(grant))
    }

    /// §14.9: the held quests, by when they arrived (then id), and when the next is due. The
    /// schedule's row stays locked to the end of the transaction, so a second read of the account
    /// waits for it: a top-up reads, then writes what it read was due (R1304000).
    pub async fn economy_quests_get(&mut self, profile_id: &str) -> StoreResult<QuestBook> {
        economy_dispatch!(self, quests_get(profile_id))
    }

    /// Applies a quest's change and writes its ledger row: `Arrived` holds it (progress 0, arrived at
    /// the grant's `at`), `Progressed` adds its progress, `Completed` and `Removed` let it go. False
    /// when an arrival is already held, or another change is not held or would take progress below 0.
    pub async fn economy_quests_change(&mut self, grant: &QuestGrant) -> StoreResult<bool> {
        check_quest(grant)?;
        economy_dispatch!(self, quests_change(grant))
    }

    /// §14.9: when the next quest is due (`None`: none is). A schedule, not a holding: no ledger row.
    pub async fn economy_quests_set_next_due(
        &mut self,
        profile_id: &str,
        next_due_at: Option<i64>,
    ) -> StoreResult<()> {
        economy_dispatch!(self, quests_set_next_due(profile_id, next_due_at))
    }

    /// R2210000: how many quests the profile replaced with `at` in `[from, until)` (ms): its `Removed`
    /// rows with the quest reason. A replace reads it under the account's economy lock.
    pub async fn economy_quests_removed_count(
        &mut self,
        profile_id: &str,
        from: i64,
        until: i64,
    ) -> StoreResult<i64> {
        economy_dispatch!(self, quests_removed_count(profile_id, from, until))
    }

    /// §14.2: the cosmetics the account owns, per card and on the account.
    pub async fn economy_cosmetics_get(&mut self, profile_id: &str) -> StoreResult<OwnedCosmetics> {
        economy_dispatch!(self, cosmetics_get(profile_id))
    }

    /// Owns (+1) or clears (−1) a cosmetic, on a card or on the account, and writes its ledger row.
    /// False when it is already owned or, for a clear, not owned.
    pub async fn economy_cosmetics_grant(&mut self, grant: &CosmeticGrant) -> StoreResult<bool> {
        check_cosmetic(grant)?;
        economy_dispatch!(self, cosmetics_grant(grant))
    }

    /// R3212000: [`Tx::economy_cosmetics_grant`] owning several cosmetics for one account, in one
    /// statement, each writing its ledger row in order. False, writing nothing, when any is owned
    /// already. A clear (−1) or a cosmetic listed twice on one card (or twice on the account) is refused.
    pub async fn economy_cosmetics_grant_all(&mut self, grants: &[CosmeticGrant]) -> StoreResult<bool> {
        check_cosmetic_batch(grants, 1)?;
        if grants.is_empty() {
            return Ok(true);
        }
        economy_dispatch!(self, cosmetics_grant_all(grants))
    }

    /// [`Tx::economy_cosmetics_grant_all`]'s clear (R1300000's): several cosmetics of one account
    /// cleared in one statement, each writing its ledger row in order. False, writing nothing, when any
    /// is not owned. An own (+1) or a cosmetic listed twice is refused.
    pub async fn economy_cosmetics_clear_all(&mut self, grants: &[CosmeticGrant]) -> StoreResult<bool> {
        check_cosmetic_batch(grants, -1)?;
        if grants.is_empty() {
            return Ok(true);
        }
        economy_dispatch!(self, cosmetics_clear_all(grants))
    }

    /// R1834000: the account's per-card picks, by card.
    pub async fn economy_card_picks_get(&mut self, profile_id: &str) -> StoreResult<Vec<CardPicks>> {
        economy_dispatch!(self, card_picks_get(profile_id))
    }

    /// R9962000: what each of `profile_ids` owns and wears of `card_ids`, in the order asked, in as many round trips
    /// however many are asked for.
    pub async fn economy_wardrobes_get(
        &mut self,
        profile_ids: &[String],
        card_ids: &[String],
    ) -> StoreResult<Vec<Wardrobe>> {
        if profile_ids.is_empty() {
            return Ok(Vec::new());
        }
        economy_dispatch!(self, wardrobes_get(profile_ids, card_ids))
    }

    /// R1834000: writes one card's picks whole, replacing what it held; empty picks delete its row.
    /// A current-state table with no ledger: a pick is no holding (§14.11).
    pub async fn economy_card_picks_put(
        &mut self,
        profile_id: &str,
        picks: &CardPicks,
        at: i64,
    ) -> StoreResult<()> {
        economy_dispatch!(self, card_picks_put(profile_id, picks, at))
    }

    /// R1834000: a device's one-time upload: writes each card's picks the account holds no row for,
    /// never touching one it holds, an empty entry writing nothing. Answers how many it wrote.
    pub async fn economy_card_picks_upload(
        &mut self,
        profile_id: &str,
        picks: &[CardPicks],
        at: i64,
    ) -> StoreResult<u64> {
        economy_dispatch!(self, card_picks_upload(profile_id, picks, at))
    }

    /// R1834005: every cosmetic some person owns, by cosmetic then card. Read by the ladder bots'
    /// wardrobes, never by a client.
    pub async fn economy_cosmetic_owners(&mut self) -> StoreResult<Vec<CosmeticOwners>> {
        economy_dispatch!(self, cosmetic_owners())
    }

    /// §14.11: every economy ledger row of the account, each table's oldest first.
    pub async fn economy_ledger_get(&mut self, profile_id: &str) -> StoreResult<EconomyLedger> {
        economy_dispatch!(self, ledger_get(profile_id))
    }

    pub async fn economy_practice_seed_insert(&mut self, seed: &PracticeSeed) -> StoreResult<()> {
        economy_dispatch!(self, practice_seed_insert(seed))
    }

    /// The profile's seed `seed`, or `None` when it has none by that name (another profile's included).
    pub async fn economy_practice_seed_get(
        &mut self,
        profile_id: &str,
        seed: &str,
    ) -> StoreResult<Option<PracticeSeed>> {
        economy_dispatch!(self, practice_seed_get(profile_id, seed))
    }

    /// R1303001: marks the profile's seed claimed at `at`, keeping `claim` with it until it settles
    /// (R2422000). False when it has no such seed or it was claimed already, so two claims racing for
    /// one seed burn it once.
    pub async fn economy_practice_seed_claim(
        &mut self,
        profile_id: &str,
        seed: &str,
        at: i64,
        claim: &PracticeClaim,
    ) -> StoreResult<bool> {
        economy_dispatch!(self, practice_seed_claim(profile_id, seed, at, claim))
    }

    /// R2422000: marks the profile's claimed seed settled with `outcome` at `at` and clears its claim.
    /// False when the profile has no such seed, it is unclaimed or it settled already, so a pay that
    /// marks it first in its own transaction lands once whoever runs it.
    pub async fn economy_practice_seed_settle(
        &mut self,
        profile_id: &str,
        seed: &str,
        outcome: PracticeOutcome,
        at: i64,
    ) -> StoreResult<bool> {
        economy_dispatch!(self, practice_seed_settle(profile_id, seed, outcome, at))
    }

    /// R9566000: keeps `answer`, what the claim answers, with the profile's settled seed. Written by the
    /// settle that marked the seed, in its transaction; false when the seed is not settled or holds one.
    pub async fn economy_practice_seed_answer(
        &mut self,
        profile_id: &str,
        seed: &str,
        answer: &serde_json::Value,
    ) -> StoreResult<bool> {
        economy_dispatch!(self, practice_seed_answer(profile_id, seed, answer))
    }

    /// R2422000: every profile's seeds that keep an unsettled claim made before `claimed_before`,
    /// oldest claim first (then by seed): what the retention loop settles.
    pub async fn economy_practice_seeds_unsettled(
        &mut self,
        claimed_before: i64,
    ) -> StoreResult<Vec<PracticeSeed>> {
        economy_dispatch!(self, practice_seeds_unsettled(claimed_before))
    }

    /// R2379000: deletes the profile's seed `seed` while it is unclaimed. False when the profile has
    /// no such seed (another profile's included) or it was claimed.
    pub async fn economy_practice_seed_release(&mut self, profile_id: &str, seed: &str) -> StoreResult<bool> {
        economy_dispatch!(self, practice_seed_release(profile_id, seed))
    }

    /// R1483000, R3500001: how many of the profile's seeds issued at or after `issued_since` are
    /// unclaimed or hold an unsettled claim, so a claim waiting for its check keeps its place; one whose
    /// settle never came stops counting at `issued_since`, with the seed's lifetime.
    pub async fn economy_practice_seeds_open(
        &mut self,
        profile_id: &str,
        issued_since: i64,
    ) -> StoreResult<i64> {
        economy_dispatch!(self, practice_seeds_open(profile_id, issued_since))
    }

    /// R1303001: deletes the profile's seeds issued before `issued_before`, claimed or not, but an
    /// unsettled claim, which stays until it settles (R2422000).
    pub async fn economy_practice_seeds_prune(
        &mut self,
        profile_id: &str,
        issued_before: i64,
    ) -> StoreResult<()> {
        economy_dispatch!(self, practice_seeds_prune(profile_id, issued_before))
    }

    /// R4317001: deletes every profile's seeds issued before `issued_before` that are unclaimed or
    /// settled (the per-account prune's rows, any account's) and answers how many. A claim not yet
    /// settled stays until it settles (R2422000).
    pub async fn economy_practice_seeds_purge(&mut self, issued_before: i64) -> StoreResult<u64> {
        economy_dispatch!(self, practice_seeds_purge(issued_before))
    }

    /// Adds one to `bucket`'s count on the UTC day of `at`. The caller counts last in the transaction
    /// that decided the outcome, so the day's row is held only until it commits.
    pub async fn economy_practice_claim_count(&mut self, bucket: ClaimBucket, at: i64) -> StoreResult<()> {
        economy_dispatch!(self, practice_claim_count(bucket, at))
    }

    /// Every day's practice claim counts, oldest day first, outcomes in byte order. Read by the
    /// offline export alone (`stats-export --claims`).
    pub async fn economy_practice_claim_counts(&mut self) -> StoreResult<Vec<PracticeClaimCount>> {
        economy_dispatch!(self, practice_claim_counts())
    }

    /// R2124000: the profile's row for `key`; `None` for a key it never sent (another profile's
    /// included).
    pub async fn economy_idempotency_get(
        &mut self,
        profile_id: &str,
        key: &str,
    ) -> StoreResult<Option<IdempotencyRow>> {
        economy_dispatch!(self, idempotency_get(profile_id, key))
    }

    /// R2124000: writes a spend's key and its answer, in the spend's transaction. A key the profile
    /// holds already is refused, as the primary key refuses it.
    pub async fn economy_idempotency_put(&mut self, row: &IdempotencyRow) -> StoreResult<()> {
        check_idempotency(row)?;
        economy_dispatch!(self, idempotency_put(row))
    }

    /// R2124000: deletes every profile's keys written before `created_before`; answers how many.
    pub async fn economy_idempotency_sweep(&mut self, created_before: i64) -> StoreResult<u64> {
        economy_dispatch!(self, idempotency_sweep(created_before))
    }

    /// R2875000: the ids of the news entries the profile claimed.
    pub async fn economy_news_claims_get(&mut self, profile_id: &str) -> StoreResult<Vec<String>> {
        economy_dispatch!(self, news_claims_get(profile_id))
    }

    /// R2875000: marks the profile's claim of the news entry `news_id` at `at`. False when it claimed
    /// it already, as the table's key refuses a second row. An id that is no slug is refused.
    pub async fn economy_news_claim(
        &mut self,
        profile_id: &str,
        news_id: &str,
        at: i64,
    ) -> StoreResult<bool> {
        if !crate::cosmetics::is_slug(news_id) {
            return Err(refused(format!("a news id is a slug, not {news_id:?}")));
        }
        economy_dispatch!(self, news_claim(profile_id, news_id, at))
    }

    /// R3191000: [`Tx::economy_news_claim`] of each id in one statement: answers the ids it wrote
    /// (those not claimed before), in the order given. An id that is no slug, or listed twice, is
    /// refused.
    pub async fn economy_news_claim_all(
        &mut self,
        profile_id: &str,
        news_ids: &[String],
        at: i64,
    ) -> StoreResult<Vec<String>> {
        for (index, news_id) in news_ids.iter().enumerate() {
            if !crate::cosmetics::is_slug(news_id) {
                return Err(refused(format!("a news id is a slug, not {news_id:?}")));
            }
            if news_ids[..index].contains(news_id) {
                return Err(refused(format!("{news_id:?} is listed twice")));
            }
        }
        if news_ids.is_empty() {
            return Ok(Vec::new());
        }
        economy_dispatch!(self, news_claim_all(profile_id, news_ids, at))
    }

    /// R3013000: the account's card proficiency, by card.
    pub async fn economy_card_proficiency_get(
        &mut self,
        profile_id: &str,
    ) -> StoreResult<Vec<CardProficiency>> {
        economy_dispatch!(self, card_proficiency_get(profile_id))
    }

    /// R3013000: writes each row's plays and level, inserting a card the account holds no row for and
    /// never touching a stamp (a new row wears none); a row whose level falls below its stamp is
    /// refused. A current-state table with no ledger: a level is progress, no holding (§14.11).
    pub async fn economy_card_proficiency_put(
        &mut self,
        profile_id: &str,
        rows: &[CardProficiency],
        at: i64,
    ) -> StoreResult<()> {
        for (index, row) in rows.iter().enumerate() {
            check_proficiency(row)?;
            // One statement writes the lot in Postgres, which takes a card once.
            if rows[..index].iter().any(|held| held.card_id == row.card_id) {
                return Err(refused(format!("{:?} is listed twice", row.card_id)));
            }
        }
        economy_dispatch!(self, card_proficiency_put(profile_id, rows, at))
    }

    /// R3013001: sets the stamp `card_id` wears, or clears it with `None`. False when the account
    /// holds no row for the card or its level has not reached the stamp. A stamp outside
    /// `1..=PROFICIENCY_LEVELS` is refused.
    pub async fn economy_card_proficiency_stamp(
        &mut self,
        profile_id: &str,
        card_id: &str,
        stamp: Option<i64>,
        at: i64,
    ) -> StoreResult<bool> {
        if let Some(stamp) = stamp.filter(|stamp| !is_stamp(*stamp)) {
            return Err(refused(format!(
                "a stamp is 1 to {PROFICIENCY_LEVELS}, not {stamp}"
            )));
        }
        economy_dispatch!(self, card_proficiency_stamp(profile_id, card_id, stamp, at))
    }

    /// R1301003: a lock on the account's economy until the transaction ends, so two pack openings at
    /// once run one after the other and neither rolls on counters the other is moving. A lock, not a
    /// holding: no ledger row.
    pub async fn economy_lock_account(&mut self, profile_id: &str) -> StoreResult<()> {
        economy_dispatch!(self, lock_account(profile_id))
    }

    /// [`Tx::economy_lock_account`] on each of these, one after the other in the order of their ids.
    pub async fn economy_lock_accounts(&mut self, profile_ids: &[&str]) -> StoreResult<()> {
        let mut ids = profile_ids.to_vec();
        ids.sort_unstable();
        economy_dispatch!(self, lock_accounts(&ids))
    }

    /// What each account's `game` Jlore from `from` until `until` (ms) adds up to, and its set tracks, by set.
    pub async fn economy_payout_reads(
        &mut self,
        profile_ids: &[&str],
        from: i64,
        until: i64,
    ) -> StoreResult<Vec<(i64, Vec<SetTrack>)>> {
        economy_dispatch!(self, payout_reads(profile_ids, from, until))
    }

    /// Adds each grant to its account's holding and writes its ledger row, all in one statement. A wallet or a
    /// count only gains; a track that would be none is an error.
    pub async fn economy_payouts_write(&mut self, payouts: &Payouts) -> StoreResult<()> {
        for grant in &payouts.jlore {
            check_jlore(grant)?;
        }
        for grant in &payouts.items {
            check_inventory(grant)?;
        }
        for grant in &payouts.tracks {
            check_track(grant)?;
        }
        let jlore = payouts.jlore.iter().map(|grant| grant.delta);
        let mut deltas = jlore.chain(payouts.items.iter().map(|grant| grant.delta));
        if let Some(spend) = deltas.find(|delta| *delta < 0) {
            return Err(refused(format!("a payout only adds, not {spend}")));
        }
        economy_dispatch!(self, payouts_write(payouts))
    }
}

/// Migration 0045's `on delete cascade`, in the fake (`db::fake::remove_profile_rows`): every row of a
/// deleted profile goes, its ledgers' with it (0012's rule).
pub fn remove_economy_rows(tables: &mut EconomyTables, profile_id: &str) {
    tables.wallets.retain(|(owner, _)| owner != profile_id);
    tables.inventory.retain(|(owner, _)| owner != profile_id);
    tables.counters.retain(|(owner, _)| owner != profile_id);
    tables.tracks.retain(|(owner, _)| owner != profile_id);
    tables.held_quests.retain(|(owner, _)| owner != profile_id);
    tables.quest_schedules.retain(|(owner, _)| owner != profile_id);
    tables.card_cosmetics.retain(|(owner, _, _)| owner != profile_id);
    tables.account_cosmetics.retain(|(owner, _)| owner != profile_id);
    tables.jlore_grants.retain(|grant| grant.profile_id != profile_id);
    tables
        .inventory_grants
        .retain(|grant| grant.profile_id != profile_id);
    tables
        .counter_grants
        .retain(|grant| grant.profile_id != profile_id);
    tables.track_grants.retain(|grant| grant.profile_id != profile_id);
    tables.quest_grants.retain(|grant| grant.profile_id != profile_id);
    tables
        .cosmetic_grants
        .retain(|grant| grant.profile_id != profile_id);
    tables.practice_seeds.retain(|seed| seed.profile_id != profile_id);
    tables.card_picks.retain(|(owner, _)| owner != profile_id);
    tables.idempotency_keys.retain(|row| row.profile_id != profile_id);
    tables.news_claims.retain(|row| row.profile_id != profile_id);
    tables.card_proficiency.retain(|(owner, _)| owner != profile_id);
    tables.fleet_tracks.retain(|(owner, _)| owner != profile_id);
    tables.fleet_grants.retain(|grant| grant.profile_id != profile_id);
}

// Postgres (migration 0045)

/// R2210000: one day's quest rows of one change and reason, a range of migration 0116's index
/// (`tests/store/quest_plans.rs`).
pub const QUESTS_REMOVED_COUNT_SQL: &str = "select count(*)::bigint from public.quest_grants
  where profile_id = $1::uuid and change = $2::text and reason = $3::text
    and at >= to_timestamp($4::double precision / 1000.0)
    and at < to_timestamp($5::double precision / 1000.0)";

mod pg {
    use std::collections::BTreeMap;

    use sqlx::Row;
    use sqlx::postgres::PgRow;
    use time::OffsetDateTime;

    use super::Wardrobe;
    use super::{
        CardCosmetic, CardPicks, CardProficiency, CosmeticGrant, CosmeticOwners, CounterEntry, CounterGrant,
        EconomyLedger, EconomyReason, FleetGrant, FleetRow, FleetTrack, FullArtPick, GameJloreTotals,
        HeldQuest, IdempotencyRow, InventoryEntry, InventoryGrant, JloreGrant, JloreReason, OwnedCosmetics,
        Payouts, PracticeClaim, PracticeClaimCount, PracticeOutcome, PracticeSeed, PracticeSettled,
        QuestBook, QuestChange, QuestGrant, SetTrack, TrackGrant, count_after, fleet_after, from_literal,
        literal, track_after,
    };
    use crate::admin::daily::day_of;
    use crate::auth::is_uuid;
    use crate::config::SET_TRACK_FIRST_LEVEL;
    // `db::pg`'s session and row helpers: every method re-stamps its subject first (`run_as`), so it
    // runs as `service_role` with `request.jwt.claim.sub` the profile the call is about.
    use crate::db::pg::{PgTx, ms_of, player_settings_get_many, run_as, uuid_text};
    use crate::db::store::StoreError;
    use crate::economy::practice::ClaimBucket;

    /// The ledger columns every `_all` statement binds after its own: each grant's `delta`, `reason`
    /// (`reasons`, read as literals), `ref`, `dev` and `at`, one array each in the grants' order.
    macro_rules! bind_ledger_columns {
        ($query:expr, $grants:expr, $reasons:expr) => {
            $query
                .bind(
                    $grants
                        .iter()
                        .map(|grant| grant.delta)
                        .collect::<Vec<i64>>(),
                )
                .bind($reasons)
                .bind(
                    $grants
                        .iter()
                        .map(|grant| grant.reference.clone())
                        .collect::<Vec<Option<String>>>(),
                )
                .bind($grants.iter().map(|grant| grant.dev).collect::<Vec<bool>>())
                .bind($grants.iter().map(|grant| grant.at).collect::<Vec<i64>>())
        };
    }

    fn at_of(row: &PgRow) -> Result<i64, StoreError> {
        Ok(ms_of(row.try_get("at")?))
    }

    pub async fn jlore_get(t: &mut PgTx<'_>, profile_id: &str) -> Result<i64, StoreError> {
        run_as(t, Some(profile_id)).await?;
        let held: Option<i64> =
            sqlx::query_scalar("select jlore from public.wallets where profile_id = $1::uuid")
                .bind(profile_id)
                .fetch_optional(&mut **t)
                .await?;
        Ok(held.unwrap_or(0))
    }

    /// Three statements: the balance, locked; the refusal, decided here; then the wallet and the
    /// ledger row. An absent wallet is inserted rather than upserted over with a spend, since Postgres
    /// checks the proposed row (`jlore >= 0`) before the conflict.
    pub async fn jlore_grant(t: &mut PgTx<'_>, grant: &JloreGrant) -> Result<Option<i64>, StoreError> {
        run_as(t, Some(grant.profile_id.as_str())).await?;
        let held: Option<i64> =
            sqlx::query_scalar("select jlore from public.wallets where profile_id = $1::uuid for update")
                .bind(grant.profile_id.as_str())
                .fetch_optional(&mut **t)
                .await?;
        if count_after(held, grant.delta).is_none() {
            return Ok(None);
        }
        let jlore: i64 = if held.is_some() {
            sqlx::query_scalar(
                "update public.wallets set jlore = jlore + $2::bigint
                  where profile_id = $1::uuid
              returning jlore",
            )
        } else {
            sqlx::query_scalar(
                "insert into public.wallets (profile_id, jlore) values ($1::uuid, $2::bigint)
                 on conflict (profile_id) do update set jlore = public.wallets.jlore + $2::bigint
                 returning jlore",
            )
        }
        .bind(grant.profile_id.as_str())
        .bind(grant.delta)
        .fetch_one(&mut **t)
        .await?;
        sqlx::query(
            "insert into public.jlore_grants (profile_id, delta, reason, ref, dev, at)
             values ($1::uuid, $2::bigint, $3::text, $4::text, $5::boolean,
                     to_timestamp($6::double precision / 1000.0))",
        )
        .bind(grant.profile_id.as_str())
        .bind(grant.delta)
        .bind(literal(&grant.reason)?)
        .bind(grant.reference.as_deref())
        .bind(grant.dev)
        .bind(grant.at)
        .execute(&mut **t)
        .await?;
        Ok(Some(jlore))
    }

    /// One statement for every grant (`unnest`): the wallet upserted by their sum, above 0 (the `Tx`
    /// method refuses a spend), so no proposed row breaks `jlore >= 0` and no balance needs reading
    /// first; then a ledger row per grant, in order.
    pub async fn jlore_grant_all(t: &mut PgTx<'_>, grants: &[JloreGrant]) -> Result<(), StoreError> {
        let Some(first) = grants.first() else {
            return Ok(());
        };
        run_as(t, Some(first.profile_id.as_str())).await?;
        let reasons = grants
            .iter()
            .map(|grant| literal(&grant.reason))
            .collect::<Result<Vec<String>, StoreError>>()?;
        let query = sqlx::query(
            "with g as (
               select * from unnest($2::int8[], $3::text[], $4::text[], $5::boolean[], $6::int8[])
                        with ordinality as g(delta, reason, ref, dev, at, n)
             ), wallet as (
               insert into public.wallets (profile_id, jlore)
               select $1::uuid, sum(delta)::bigint from g
               on conflict (profile_id) do update set jlore = public.wallets.jlore + excluded.jlore
             )
             insert into public.jlore_grants (profile_id, delta, reason, ref, dev, at)
             select $1::uuid, delta, reason, ref, dev, to_timestamp(at::double precision / 1000.0)
               from g order by n",
        )
        .bind(first.profile_id.as_str());
        bind_ledger_columns!(query, grants, reasons)
            .execute(&mut **t)
            .await?;
        Ok(())
    }

    /// One aggregate over the profile's `game` rows from `from` until `until`, read as one range of
    /// `jlore_grants_profile_reason_at_idx` (migration 0098, tests/sql CHECK 27).
    pub async fn game_jlore_totals(
        t: &mut PgTx<'_>,
        profile_id: &str,
        from: i64,
        until: i64,
        reference: &str,
    ) -> Result<GameJloreTotals, StoreError> {
        // A deleted seat reads back as the empty id (`db/pg.rs`, KNOWN DIVERGENCES, deleted
        // accounts), which has no rows and which Postgres would refuse as a uuid.
        if !is_uuid(profile_id) {
            return Ok(GameJloreTotals::default());
        }
        run_as(t, Some(profile_id)).await?;
        let (day, reference): (i64, i64) = sqlx::query_as(
            "select coalesce(sum(delta), 0)::bigint,
                    coalesce(sum(delta) filter (where ref = $5::text), 0)::bigint
               from public.jlore_grants
              where profile_id = $1::uuid and reason = $2::text
                and at >= to_timestamp($3::double precision / 1000.0)
                and at < to_timestamp($4::double precision / 1000.0)",
        )
        .bind(profile_id)
        .bind(literal(&JloreReason::Game)?)
        .bind(from)
        .bind(until)
        .bind(reference)
        .fetch_one(&mut **t)
        .await?;
        Ok(GameJloreTotals { day, reference })
    }

    pub async fn game_jlore_totals_many(
        t: &mut PgTx<'_>,
        profile_ids: &[&str],
        from: i64,
        until: i64,
        reference: &str,
    ) -> Result<Vec<GameJloreTotals>, StoreError> {
        let known: Vec<String> = profile_ids
            .iter()
            .filter(|id| is_uuid(id))
            .map(|id| id.to_ascii_lowercase())
            .collect();
        if known.is_empty() {
            return Ok(vec![GameJloreTotals::default(); profile_ids.len()]);
        }
        run_as(t, None).await?;
        let rows = sqlx::query(
            "select profile_id::text as profile_id,
                    coalesce(sum(delta), 0)::bigint as day,
                    coalesce(sum(delta) filter (where ref = $5::text), 0)::bigint as reference
               from public.jlore_grants
              where profile_id = any($1::uuid[]) and reason = $2::text
                and at >= to_timestamp($3::double precision / 1000.0)
                and at < to_timestamp($4::double precision / 1000.0)
              group by profile_id",
        )
        .bind(known)
        .bind(literal(&JloreReason::Game)?)
        .bind(from)
        .bind(until)
        .bind(reference)
        .fetch_all(&mut **t)
        .await?;
        let mut found: std::collections::BTreeMap<String, GameJloreTotals> =
            std::collections::BTreeMap::new();
        for row in &rows {
            found.insert(
                row.try_get::<String, _>("profile_id")?,
                GameJloreTotals {
                    day: row.try_get("day")?,
                    reference: row.try_get("reference")?,
                },
            );
        }
        Ok(profile_ids
            .iter()
            .map(|id| found.get(&id.to_ascii_lowercase()).copied().unwrap_or_default())
            .collect())
    }

    pub async fn inventory_get(
        t: &mut PgTx<'_>,
        profile_id: &str,
    ) -> Result<Vec<InventoryEntry>, StoreError> {
        run_as(t, Some(profile_id)).await?;
        let rows = sqlx::query(
            r#"select item, key, count from public.inventory
                where profile_id = $1::uuid
                order by item collate "C", key collate "C""#,
        )
        .bind(profile_id)
        .fetch_all(&mut **t)
        .await?;
        rows.iter()
            .map(|row| -> Result<InventoryEntry, StoreError> {
                Ok(InventoryEntry {
                    item: from_literal(row.try_get("item")?)?,
                    key: row.try_get("key")?,
                    count: row.try_get("count")?,
                })
            })
            .collect()
    }

    /// `jlore_grant`'s three statements, over `inventory`.
    pub async fn inventory_grant(
        t: &mut PgTx<'_>,
        grant: &InventoryGrant,
    ) -> Result<Option<i64>, StoreError> {
        run_as(t, Some(grant.profile_id.as_str())).await?;
        let item = literal(&grant.item)?;
        let held: Option<i64> = sqlx::query_scalar(
            "select count from public.inventory
              where profile_id = $1::uuid and item = $2::text and key = $3::text
                for update",
        )
        .bind(grant.profile_id.as_str())
        .bind(item.as_str())
        .bind(grant.key.as_str())
        .fetch_optional(&mut **t)
        .await?;
        if count_after(held, grant.delta).is_none() {
            return Ok(None);
        }
        let count: i64 = if held.is_some() {
            sqlx::query_scalar(
                "update public.inventory set count = count + $4::bigint
                  where profile_id = $1::uuid and item = $2::text and key = $3::text
              returning count",
            )
        } else {
            sqlx::query_scalar(
                "insert into public.inventory (profile_id, item, key, count)
                 values ($1::uuid, $2::text, $3::text, $4::bigint)
                 on conflict (profile_id, item, key)
                 do update set count = public.inventory.count + $4::bigint
                 returning count",
            )
        }
        .bind(grant.profile_id.as_str())
        .bind(item.as_str())
        .bind(grant.key.as_str())
        .bind(grant.delta)
        .fetch_one(&mut **t)
        .await?;
        sqlx::query(
            "insert into public.inventory_grants (profile_id, item, key, delta, reason, ref, dev, at)
             values ($1::uuid, $2::text, $3::text, $4::bigint, $5::text, $6::text, $7::boolean,
                     to_timestamp($8::double precision / 1000.0))",
        )
        .bind(grant.profile_id.as_str())
        .bind(item.as_str())
        .bind(grant.key.as_str())
        .bind(grant.delta)
        .bind(literal(&grant.reason)?)
        .bind(grant.reference.as_deref())
        .bind(grant.dev)
        .bind(grant.at)
        .execute(&mut **t)
        .await?;
        Ok(Some(count))
    }

    /// `jlore_grant_all`'s one statement over `inventory`: one upsert per item and key by its grants'
    /// sum (so no row is touched twice), then a ledger row per grant.
    pub async fn inventory_grant_all(t: &mut PgTx<'_>, grants: &[InventoryGrant]) -> Result<(), StoreError> {
        let Some(first) = grants.first() else {
            return Ok(());
        };
        run_as(t, Some(first.profile_id.as_str())).await?;
        let items = grants
            .iter()
            .map(|grant| literal(&grant.item))
            .collect::<Result<Vec<String>, StoreError>>()?;
        let reasons = grants
            .iter()
            .map(|grant| literal(&grant.reason))
            .collect::<Result<Vec<String>, StoreError>>()?;
        let query = sqlx::query(
            "with g as (
               select * from unnest($2::text[], $3::text[], $4::int8[], $5::text[], $6::text[],
                                    $7::boolean[], $8::int8[])
                        with ordinality as g(item, key, delta, reason, ref, dev, at, n)
             ), counts as (
               insert into public.inventory (profile_id, item, key, count)
               select $1::uuid, item, key, sum(delta)::bigint from g group by item, key
               on conflict (profile_id, item, key)
               do update set count = public.inventory.count + excluded.count
             )
             insert into public.inventory_grants (profile_id, item, key, delta, reason, ref, dev, at)
             select $1::uuid, item, key, delta, reason, ref, dev,
                    to_timestamp(at::double precision / 1000.0)
               from g order by n",
        )
        .bind(first.profile_id.as_str())
        .bind(items)
        .bind(
            grants
                .iter()
                .map(|grant| grant.key.clone())
                .collect::<Vec<String>>(),
        );
        bind_ledger_columns!(query, grants, reasons)
            .execute(&mut **t)
            .await?;
        Ok(())
    }

    /// One statement for every grant (`unnest`): `s` finds the lowest each item and key's running count
    /// falls to in grant order (`low`); only if no held count goes below 0 (`ok`) are held rows updated
    /// by their sum, absent ones inserted, and every grant's ledger row written in order. The update and
    /// the insert are apart for `jlore_grant`'s reason (`count >= 0`). Answers `ok`.
    pub async fn inventory_write_all(
        t: &mut PgTx<'_>,
        grants: &[InventoryGrant],
    ) -> Result<bool, StoreError> {
        let Some(first) = grants.first() else {
            return Ok(true);
        };
        run_as(t, Some(first.profile_id.as_str())).await?;
        let items = grants
            .iter()
            .map(|grant| literal(&grant.item))
            .collect::<Result<Vec<String>, StoreError>>()?;
        let reasons = grants
            .iter()
            .map(|grant| literal(&grant.reason))
            .collect::<Result<Vec<String>, StoreError>>()?;
        let query = sqlx::query_scalar(
            "with g as (
               select * from unnest($2::text[], $3::text[], $4::int8[], $5::text[], $6::text[],
                                    $7::boolean[], $8::int8[])
                        with ordinality as g(item, key, delta, reason, ref, dev, at, n)
             ), s as (
               select item, key, sum(delta)::bigint as delta, min(run)::bigint as low
                 from (select item, key, delta,
                              sum(delta) over (partition by item, key order by n) as run
                         from g) as r
                group by item, key
             ), h as (
               select s.item, s.key, s.delta, s.low, i.count
                 from s left join public.inventory i
                   on i.profile_id = $1::uuid and i.item = s.item and i.key = s.key
             ), ok as (
               select coalesce(bool_and(coalesce(h.count, 0) + h.low >= 0), true) as fits from h
             ), moved as (
               update public.inventory i set count = i.count + h.delta
                 from h, ok
                where ok.fits and h.count is not null
                  and i.profile_id = $1::uuid and i.item = h.item and i.key = h.key
             ), added as (
               insert into public.inventory (profile_id, item, key, count)
               select $1::uuid, h.item, h.key, h.delta from h, ok where ok.fits and h.count is null
               on conflict (profile_id, item, key)
               do update set count = public.inventory.count + excluded.count
             ), rows as (
               insert into public.inventory_grants (profile_id, item, key, delta, reason, ref, dev, at)
               select $1::uuid, g.item, g.key, g.delta, g.reason, g.ref, g.dev,
                      to_timestamp(g.at::double precision / 1000.0)
                 from g, ok where ok.fits order by g.n
             )
             select fits from ok",
        )
        .bind(first.profile_id.as_str())
        .bind(items)
        .bind(
            grants
                .iter()
                .map(|grant| grant.key.clone())
                .collect::<Vec<String>>(),
        );
        let fits: bool = bind_ledger_columns!(query, grants, reasons)
            .fetch_one(&mut **t)
            .await?;
        Ok(fits)
    }

    pub async fn counters_get(t: &mut PgTx<'_>, profile_id: &str) -> Result<Vec<CounterEntry>, StoreError> {
        run_as(t, Some(profile_id)).await?;
        let rows = sqlx::query(
            r#"select counter, pack, value from public.economy_counters
                where profile_id = $1::uuid
                order by counter collate "C", pack collate "C""#,
        )
        .bind(profile_id)
        .fetch_all(&mut **t)
        .await?;
        rows.iter()
            .map(|row| -> Result<CounterEntry, StoreError> {
                Ok(CounterEntry {
                    counter: from_literal(row.try_get("counter")?)?,
                    pack: row.try_get("pack")?,
                    value: row.try_get("value")?,
                })
            })
            .collect()
    }

    /// `jlore_grant`'s three statements, over `economy_counters`.
    pub async fn counters_grant(t: &mut PgTx<'_>, grant: &CounterGrant) -> Result<Option<i64>, StoreError> {
        run_as(t, Some(grant.profile_id.as_str())).await?;
        let counter = literal(&grant.counter)?;
        let held: Option<i64> = sqlx::query_scalar(
            "select value from public.economy_counters
              where profile_id = $1::uuid and counter = $2::text and pack = $3::text
                for update",
        )
        .bind(grant.profile_id.as_str())
        .bind(counter.as_str())
        .bind(grant.pack.as_str())
        .fetch_optional(&mut **t)
        .await?;
        if count_after(held, grant.delta).is_none() {
            return Ok(None);
        }
        let value: i64 = if held.is_some() {
            sqlx::query_scalar(
                "update public.economy_counters set value = value + $4::bigint
                  where profile_id = $1::uuid and counter = $2::text and pack = $3::text
              returning value",
            )
        } else {
            sqlx::query_scalar(
                "insert into public.economy_counters (profile_id, counter, pack, value)
                 values ($1::uuid, $2::text, $3::text, $4::bigint)
                 on conflict (profile_id, counter, pack)
                 do update set value = public.economy_counters.value + $4::bigint
                 returning value",
            )
        }
        .bind(grant.profile_id.as_str())
        .bind(counter.as_str())
        .bind(grant.pack.as_str())
        .bind(grant.delta)
        .fetch_one(&mut **t)
        .await?;
        sqlx::query(
            "insert into public.economy_counter_grants (profile_id, counter, pack, delta, reason, ref, dev, at)
             values ($1::uuid, $2::text, $3::text, $4::bigint, $5::text, $6::text, $7::boolean,
                     to_timestamp($8::double precision / 1000.0))",
        )
        .bind(grant.profile_id.as_str())
        .bind(counter.as_str())
        .bind(grant.pack.as_str())
        .bind(grant.delta)
        .bind(literal(&grant.reason)?)
        .bind(grant.reference.as_deref())
        .bind(grant.dev)
        .bind(grant.at)
        .execute(&mut **t)
        .await?;
        Ok(Some(value))
    }

    /// `inventory_write_all`'s one statement, over `economy_counters`.
    pub async fn counters_write_all(t: &mut PgTx<'_>, grants: &[CounterGrant]) -> Result<bool, StoreError> {
        let Some(first) = grants.first() else {
            return Ok(true);
        };
        run_as(t, Some(first.profile_id.as_str())).await?;
        let counters = grants
            .iter()
            .map(|grant| literal(&grant.counter))
            .collect::<Result<Vec<String>, StoreError>>()?;
        let reasons = grants
            .iter()
            .map(|grant| literal(&grant.reason))
            .collect::<Result<Vec<String>, StoreError>>()?;
        let query = sqlx::query_scalar(
            "with g as (
               select * from unnest($2::text[], $3::text[], $4::int8[], $5::text[], $6::text[],
                                    $7::boolean[], $8::int8[])
                        with ordinality as g(counter, pack, delta, reason, ref, dev, at, n)
             ), s as (
               select counter, pack, sum(delta)::bigint as delta, min(run)::bigint as low
                 from (select counter, pack, delta,
                              sum(delta) over (partition by counter, pack order by n) as run
                         from g) as r
                group by counter, pack
             ), h as (
               select s.counter, s.pack, s.delta, s.low, c.value
                 from s left join public.economy_counters c
                   on c.profile_id = $1::uuid and c.counter = s.counter and c.pack = s.pack
             ), ok as (
               select coalesce(bool_and(coalesce(h.value, 0) + h.low >= 0), true) as fits from h
             ), moved as (
               update public.economy_counters c set value = c.value + h.delta
                 from h, ok
                where ok.fits and h.value is not null
                  and c.profile_id = $1::uuid and c.counter = h.counter and c.pack = h.pack
             ), added as (
               insert into public.economy_counters (profile_id, counter, pack, value)
               select $1::uuid, h.counter, h.pack, h.delta from h, ok where ok.fits and h.value is null
               on conflict (profile_id, counter, pack)
               do update set value = public.economy_counters.value + excluded.value
             ), rows as (
               insert into public.economy_counter_grants
                      (profile_id, counter, pack, delta, reason, ref, dev, at)
               select $1::uuid, g.counter, g.pack, g.delta, g.reason, g.ref, g.dev,
                      to_timestamp(g.at::double precision / 1000.0)
                 from g, ok where ok.fits order by g.n
             )
             select fits from ok",
        )
        .bind(first.profile_id.as_str())
        .bind(counters)
        .bind(
            grants
                .iter()
                .map(|grant| grant.pack.clone())
                .collect::<Vec<String>>(),
        );
        let fits: bool = bind_ledger_columns!(query, grants, reasons)
            .fetch_one(&mut **t)
            .await?;
        Ok(fits)
    }

    fn track_of(row: &PgRow) -> Result<SetTrack, StoreError> {
        Ok(SetTrack {
            set_id: row.try_get("set_id")?,
            xp: row.try_get("xp")?,
            level: row.try_get("level")?,
            rewards_claimed: row.try_get("rewards_claimed")?,
        })
    }

    pub async fn tracks_get(t: &mut PgTx<'_>, profile_id: &str) -> Result<Vec<SetTrack>, StoreError> {
        run_as(t, Some(profile_id)).await?;
        let rows = sqlx::query(
            r#"select set_id, xp, level, rewards_claimed from public.set_tracks
                where profile_id = $1::uuid
                order by set_id collate "C""#,
        )
        .bind(profile_id)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(track_of).collect()
    }

    /// `jlore_grant`'s three statements, over `set_tracks`: the new track is checked here
    /// (`track_after`), and an absent track is inserted from its first level.
    pub async fn tracks_grant(t: &mut PgTx<'_>, grant: &TrackGrant) -> Result<Option<SetTrack>, StoreError> {
        run_as(t, Some(grant.profile_id.as_str())).await?;
        let held = sqlx::query(
            "select set_id, xp, level, rewards_claimed from public.set_tracks
              where profile_id = $1::uuid and set_id = $2::text
                for update",
        )
        .bind(grant.profile_id.as_str())
        .bind(grant.set_id.as_str())
        .fetch_optional(&mut **t)
        .await?
        .as_ref()
        .map(track_of)
        .transpose()?;
        if track_after(held.as_ref(), grant).is_none() {
            return Ok(None);
        }
        let row = if held.is_some() {
            sqlx::query(
                "update public.set_tracks
                    set xp = xp + $3::bigint, level = level + $4::bigint,
                        rewards_claimed = rewards_claimed + $5::bigint
                  where profile_id = $1::uuid and set_id = $2::text
              returning set_id, xp, level, rewards_claimed",
            )
            .bind(grant.profile_id.as_str())
            .bind(grant.set_id.as_str())
            .bind(grant.xp)
            .bind(grant.levels)
            .bind(grant.rewards)
            .fetch_one(&mut **t)
            .await?
        } else {
            sqlx::query(
                "insert into public.set_tracks (profile_id, set_id, xp, level, rewards_claimed)
                 values ($1::uuid, $2::text, $3::bigint, $6::bigint + $4::bigint, $5::bigint)
                 on conflict (profile_id, set_id) do update
                    set xp = public.set_tracks.xp + $3::bigint,
                        level = public.set_tracks.level + $4::bigint,
                        rewards_claimed = public.set_tracks.rewards_claimed + $5::bigint
                 returning set_id, xp, level, rewards_claimed",
            )
            .bind(grant.profile_id.as_str())
            .bind(grant.set_id.as_str())
            .bind(grant.xp)
            .bind(grant.levels)
            .bind(grant.rewards)
            .bind(SET_TRACK_FIRST_LEVEL)
            .fetch_one(&mut **t)
            .await?
        };
        sqlx::query(
            "insert into public.set_track_grants (profile_id, set_id, xp, levels, rewards, reason, ref, dev, at)
             values ($1::uuid, $2::text, $3::bigint, $4::bigint, $5::bigint, $6::text, $7::text,
                     $8::boolean, to_timestamp($9::double precision / 1000.0))",
        )
        .bind(grant.profile_id.as_str())
        .bind(grant.set_id.as_str())
        .bind(grant.xp)
        .bind(grant.levels)
        .bind(grant.rewards)
        .bind(literal(&grant.reason)?)
        .bind(grant.reference.as_deref())
        .bind(grant.dev)
        .bind(grant.at)
        .execute(&mut **t)
        .await?;
        Ok(Some(track_of(&row)?))
    }

    /// Migration 0086's two tables: the track row, then the day's `game` XP. A deleted seat reads back
    /// as the empty id, with no rows.
    pub async fn fleet_get(
        t: &mut PgTx<'_>,
        profile_id: &str,
        from: i64,
        until: i64,
    ) -> Result<FleetTrack, StoreError> {
        if !is_uuid(profile_id) {
            return Ok(FleetTrack::default());
        }
        run_as(t, Some(profile_id)).await?;
        let row: Option<(i64, i64)> =
            sqlx::query_as("select xp, level from public.fleet_tracks where profile_id = $1::uuid")
                .bind(profile_id)
                .fetch_optional(&mut **t)
                .await?;
        let xp_today: i64 = sqlx::query_scalar(
            "select coalesce(sum(xp), 0)::bigint from public.fleet_track_grants
              where profile_id = $1::uuid and reason = $2::text
                and at >= to_timestamp($3::double precision / 1000.0)
                and at < to_timestamp($4::double precision / 1000.0)",
        )
        .bind(profile_id)
        .bind(literal(&EconomyReason::Game)?)
        .bind(from)
        .bind(until)
        .fetch_one(&mut **t)
        .await?;
        let (xp, level) = row.unwrap_or_default();
        Ok(FleetTrack { xp, level, xp_today })
    }

    /// `tracks_grant`'s shape over `fleet_tracks`: the new track is checked here (`fleet_after`), and
    /// an absent one is inserted from level 0.
    pub async fn fleet_grant(t: &mut PgTx<'_>, grant: &FleetGrant) -> Result<bool, StoreError> {
        run_as(t, Some(grant.profile_id.as_str())).await?;
        let held: Option<(i64, i64)> = sqlx::query_as(
            "select xp, level from public.fleet_tracks where profile_id = $1::uuid for update",
        )
        .bind(grant.profile_id.as_str())
        .fetch_optional(&mut **t)
        .await?;
        let held = held.map(|(xp, level)| FleetRow { xp, level });
        if fleet_after(held, grant).is_none() {
            return Ok(false);
        }
        sqlx::query(
            "insert into public.fleet_tracks (profile_id, xp, level)
             values ($1::uuid, $2::bigint, $3::bigint)
             on conflict (profile_id) do update
                set xp = public.fleet_tracks.xp + $2::bigint,
                    level = public.fleet_tracks.level + $3::bigint",
        )
        .bind(grant.profile_id.as_str())
        .bind(grant.xp)
        .bind(grant.levels)
        .execute(&mut **t)
        .await?;
        sqlx::query(
            "insert into public.fleet_track_grants (profile_id, xp, levels, reason, ref, dev, at)
             values ($1::uuid, $2::bigint, $3::bigint, $4::text, $5::text, $6::boolean,
                     to_timestamp($7::double precision / 1000.0))",
        )
        .bind(grant.profile_id.as_str())
        .bind(grant.xp)
        .bind(grant.levels)
        .bind(literal(&grant.reason)?)
        .bind(grant.reference.as_deref())
        .bind(grant.dev)
        .bind(grant.at)
        .execute(&mut **t)
        .await?;
        Ok(true)
    }

    pub async fn quests_get(t: &mut PgTx<'_>, profile_id: &str) -> Result<QuestBook, StoreError> {
        run_as(t, Some(profile_id)).await?;
        // The schedule first, locked, so the held quests read after it are the ones a top-up
        // under way left when it committed (R1304000).
        let due: Option<Option<OffsetDateTime>> = sqlx::query_scalar(
            "select next_due_at from public.quest_schedules where profile_id = $1::uuid for update",
        )
        .bind(profile_id)
        .fetch_optional(&mut **t)
        .await?;
        let rows = sqlx::query(
            r#"select quest_id, progress, arrived_at from public.held_quests
                where profile_id = $1::uuid
                order by arrived_at, quest_id collate "C""#,
        )
        .bind(profile_id)
        .fetch_all(&mut **t)
        .await?;
        let held = rows
            .iter()
            .map(|row| -> Result<HeldQuest, StoreError> {
                Ok(HeldQuest {
                    quest_id: row.try_get("quest_id")?,
                    progress: row.try_get("progress")?,
                    arrived_at: ms_of(row.try_get("arrived_at")?),
                })
            })
            .collect::<Result<Vec<_>, StoreError>>()?;
        Ok(QuestBook {
            held,
            next_due_at: due.flatten().map(ms_of),
        })
    }

    /// One statement for the change; the ledger row only when it touched the held quest.
    pub async fn quests_change(t: &mut PgTx<'_>, grant: &QuestGrant) -> Result<bool, StoreError> {
        run_as(t, Some(grant.profile_id.as_str())).await?;
        let done = match grant.change {
            QuestChange::Arrived => sqlx::query(
                "insert into public.held_quests (profile_id, quest_id, progress, arrived_at)
                 values ($1::uuid, $2::text, 0, to_timestamp($3::double precision / 1000.0))
                 on conflict (profile_id, quest_id) do nothing",
            )
            .bind(grant.profile_id.as_str())
            .bind(grant.quest_id.as_str())
            .bind(grant.at),
            QuestChange::Progressed => sqlx::query(
                "update public.held_quests set progress = progress + $3::bigint
                  where profile_id = $1::uuid and quest_id = $2::text
                    and progress + $3::bigint >= 0",
            )
            .bind(grant.profile_id.as_str())
            .bind(grant.quest_id.as_str())
            .bind(grant.progress),
            QuestChange::Completed | QuestChange::Removed => sqlx::query(
                "delete from public.held_quests where profile_id = $1::uuid and quest_id = $2::text",
            )
            .bind(grant.profile_id.as_str())
            .bind(grant.quest_id.as_str()),
        }
        .execute(&mut **t)
        .await?;
        if done.rows_affected() != 1 {
            return Ok(false);
        }
        sqlx::query(
            "insert into public.quest_grants (profile_id, quest_id, change, progress, reason, ref, dev, at)
             values ($1::uuid, $2::text, $3::text, $4::bigint, $5::text, $6::text, $7::boolean,
                     to_timestamp($8::double precision / 1000.0))",
        )
        .bind(grant.profile_id.as_str())
        .bind(grant.quest_id.as_str())
        .bind(literal(&grant.change)?)
        .bind(grant.progress)
        .bind(literal(&grant.reason)?)
        .bind(grant.reference.as_deref())
        .bind(grant.dev)
        .bind(grant.at)
        .execute(&mut **t)
        .await?;
        Ok(true)
    }

    pub async fn quests_set_next_due(
        t: &mut PgTx<'_>,
        profile_id: &str,
        next_due_at: Option<i64>,
    ) -> Result<(), StoreError> {
        run_as(t, Some(profile_id)).await?;
        sqlx::query(
            "insert into public.quest_schedules (profile_id, next_due_at)
             values ($1::uuid, case when $2::double precision is null then null
                                    else to_timestamp($2::double precision / 1000.0) end)
             on conflict (profile_id) do update set next_due_at = excluded.next_due_at",
        )
        .bind(profile_id)
        .bind(next_due_at)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    /// `super::QUESTS_REMOVED_COUNT_SQL`.
    pub async fn quests_removed_count(
        t: &mut PgTx<'_>,
        profile_id: &str,
        from: i64,
        until: i64,
    ) -> Result<i64, StoreError> {
        run_as(t, Some(profile_id)).await?;
        Ok(sqlx::query_scalar(super::QUESTS_REMOVED_COUNT_SQL)
            .bind(profile_id)
            .bind(literal(&QuestChange::Removed)?)
            .bind(literal(&EconomyReason::Quest)?)
            .bind(from)
            .bind(until)
            .fetch_one(&mut **t)
            .await?)
    }

    pub async fn cosmetics_get(t: &mut PgTx<'_>, profile_id: &str) -> Result<OwnedCosmetics, StoreError> {
        run_as(t, Some(profile_id)).await?;
        let cards = sqlx::query(
            r#"select card_id, cosmetic_id from public.card_cosmetics
                where profile_id = $1::uuid
                order by card_id collate "C", cosmetic_id collate "C""#,
        )
        .bind(profile_id)
        .fetch_all(&mut **t)
        .await?
        .iter()
        .map(|row| -> Result<CardCosmetic, StoreError> {
            Ok(CardCosmetic {
                card_id: row.try_get("card_id")?,
                cosmetic_id: row.try_get("cosmetic_id")?,
            })
        })
        .collect::<Result<Vec<_>, StoreError>>()?;
        let account: Vec<String> = sqlx::query_scalar(
            r#"select cosmetic_id from public.account_cosmetics
                where profile_id = $1::uuid
                order by cosmetic_id collate "C""#,
        )
        .bind(profile_id)
        .fetch_all(&mut **t)
        .await?;
        Ok(OwnedCosmetics { cards, account })
    }

    /// One statement for the holding (on a card or on the account); the ledger row only when it
    /// owned or cleared one.
    pub async fn cosmetics_grant(t: &mut PgTx<'_>, grant: &CosmeticGrant) -> Result<bool, StoreError> {
        run_as(t, Some(grant.profile_id.as_str())).await?;
        let owns = grant.delta > 0;
        let done = match (grant.card_id.as_deref(), owns) {
            (Some(card_id), true) => sqlx::query(
                "insert into public.card_cosmetics (profile_id, card_id, cosmetic_id)
                 values ($1::uuid, $2::text, $3::text)
                 on conflict (profile_id, card_id, cosmetic_id) do nothing",
            )
            .bind(grant.profile_id.as_str())
            .bind(card_id)
            .bind(grant.cosmetic_id.as_str()),
            (Some(card_id), false) => sqlx::query(
                "delete from public.card_cosmetics
                  where profile_id = $1::uuid and card_id = $2::text and cosmetic_id = $3::text",
            )
            .bind(grant.profile_id.as_str())
            .bind(card_id)
            .bind(grant.cosmetic_id.as_str()),
            (None, true) => sqlx::query(
                "insert into public.account_cosmetics (profile_id, cosmetic_id)
                 values ($1::uuid, $2::text)
                 on conflict (profile_id, cosmetic_id) do nothing",
            )
            .bind(grant.profile_id.as_str())
            .bind(grant.cosmetic_id.as_str()),
            (None, false) => sqlx::query(
                "delete from public.account_cosmetics where profile_id = $1::uuid and cosmetic_id = $2::text",
            )
            .bind(grant.profile_id.as_str())
            .bind(grant.cosmetic_id.as_str()),
        }
        .execute(&mut **t)
        .await?;
        if done.rows_affected() != 1 {
            return Ok(false);
        }
        sqlx::query(
            "insert into public.cosmetic_grants (profile_id, card_id, cosmetic_id, delta, reason, ref, dev, at)
             values ($1::uuid, $2::text, $3::text, $4::bigint, $5::text, $6::text, $7::boolean,
                     to_timestamp($8::double precision / 1000.0))",
        )
        .bind(grant.profile_id.as_str())
        .bind(grant.card_id.as_deref())
        .bind(grant.cosmetic_id.as_str())
        .bind(grant.delta)
        .bind(literal(&grant.reason)?)
        .bind(grant.reference.as_deref())
        .bind(grant.dev)
        .bind(grant.at)
        .execute(&mut **t)
        .await?;
        Ok(true)
    }

    /// One statement for every grant (`unnest`), each owning a cosmetic (the `Tx` method refuses a
    /// clear and a pair listed twice): if none is owned already (`ok`), each is owned and writes its
    /// ledger row, in order. Answers `ok`.
    pub async fn cosmetics_grant_all(t: &mut PgTx<'_>, grants: &[CosmeticGrant]) -> Result<bool, StoreError> {
        cosmetics_write_all(
            t,
            "with g as (
               select * from unnest($2::text[], $3::text[], $4::text[], $5::text[], $6::boolean[],
                                    $7::int8[])
                        with ordinality as g(card_id, cosmetic_id, reason, ref, dev, at, n)
             ), ok as (
               select not exists (
                 select 1 from g
                  where (g.card_id is not null and exists (
                           select 1 from public.card_cosmetics c
                            where c.profile_id = $1::uuid and c.card_id = g.card_id
                              and c.cosmetic_id = g.cosmetic_id))
                     or (g.card_id is null and exists (
                           select 1 from public.account_cosmetics a
                            where a.profile_id = $1::uuid and a.cosmetic_id = g.cosmetic_id))
               ) as fits
             ), cards as (
               insert into public.card_cosmetics (profile_id, card_id, cosmetic_id)
               select $1::uuid, g.card_id, g.cosmetic_id from g, ok where ok.fits and g.card_id is not null
             ), account as (
               insert into public.account_cosmetics (profile_id, cosmetic_id)
               select $1::uuid, g.cosmetic_id from g, ok where ok.fits and g.card_id is null
             ), rows as (
               insert into public.cosmetic_grants
                      (profile_id, card_id, cosmetic_id, delta, reason, ref, dev, at)
               select $1::uuid, g.card_id, g.cosmetic_id, 1, g.reason, g.ref, g.dev,
                      to_timestamp(g.at::double precision / 1000.0)
                 from g, ok where ok.fits order by g.n
             )
             select fits from ok",
            grants,
        )
        .await
    }

    /// [`cosmetics_grant_all`]'s clear: if every pair is owned (`ok`), each is deleted and writes its
    /// offsetting ledger row, in order. Answers `ok`.
    pub async fn cosmetics_clear_all(t: &mut PgTx<'_>, grants: &[CosmeticGrant]) -> Result<bool, StoreError> {
        cosmetics_write_all(
            t,
            "with g as (
               select * from unnest($2::text[], $3::text[], $4::text[], $5::text[], $6::boolean[],
                                    $7::int8[])
                        with ordinality as g(card_id, cosmetic_id, reason, ref, dev, at, n)
             ), ok as (
               select not exists (
                 select 1 from g
                  where (g.card_id is not null and not exists (
                           select 1 from public.card_cosmetics c
                            where c.profile_id = $1::uuid and c.card_id = g.card_id
                              and c.cosmetic_id = g.cosmetic_id))
                     or (g.card_id is null and not exists (
                           select 1 from public.account_cosmetics a
                            where a.profile_id = $1::uuid and a.cosmetic_id = g.cosmetic_id))
               ) as fits
             ), cards as (
               delete from public.card_cosmetics c using g, ok
                where ok.fits and c.profile_id = $1::uuid and c.card_id = g.card_id
                  and c.cosmetic_id = g.cosmetic_id
             ), account as (
               delete from public.account_cosmetics a using g, ok
                where ok.fits and g.card_id is null and a.profile_id = $1::uuid
                  and a.cosmetic_id = g.cosmetic_id
             ), rows as (
               insert into public.cosmetic_grants
                      (profile_id, card_id, cosmetic_id, delta, reason, ref, dev, at)
               select $1::uuid, g.card_id, g.cosmetic_id, -1, g.reason, g.ref, g.dev,
                      to_timestamp(g.at::double precision / 1000.0)
                 from g, ok where ok.fits order by g.n
             )
             select fits from ok",
            grants,
        )
        .await
    }

    /// Runs one of the two batch statements over `grants`, all one account's: `$1` the account, `$2` to
    /// `$7` the grants' columns, one array each. Answers its `fits`.
    async fn cosmetics_write_all(
        t: &mut PgTx<'_>,
        sql: &'static str,
        grants: &[CosmeticGrant],
    ) -> Result<bool, StoreError> {
        let Some(first) = grants.first() else {
            return Ok(true);
        };
        run_as(t, Some(first.profile_id.as_str())).await?;
        let reasons = grants
            .iter()
            .map(|grant| literal(&grant.reason))
            .collect::<Result<Vec<String>, StoreError>>()?;
        let fits: bool = sqlx::query_scalar(sql)
            .bind(first.profile_id.as_str())
            .bind(
                grants
                    .iter()
                    .map(|grant| grant.card_id.clone())
                    .collect::<Vec<Option<String>>>(),
            )
            .bind(
                grants
                    .iter()
                    .map(|grant| grant.cosmetic_id.clone())
                    .collect::<Vec<String>>(),
            )
            .bind(reasons)
            .bind(
                grants
                    .iter()
                    .map(|grant| grant.reference.clone())
                    .collect::<Vec<Option<String>>>(),
            )
            .bind(grants.iter().map(|grant| grant.dev).collect::<Vec<bool>>())
            .bind(grants.iter().map(|grant| grant.at).collect::<Vec<i64>>())
            .fetch_one(&mut **t)
            .await?;
        Ok(fits)
    }

    /// R2725000: a pick's augments as migration 0079's column holds them: NULL for none.
    fn augments_of(picks: &CardPicks) -> Option<&[String]> {
        (!picks.augments.is_empty()).then_some(picks.augments.as_slice())
    }

    fn card_picks_of(row: &PgRow) -> Result<CardPicks, StoreError> {
        Ok(CardPicks {
            card_id: row.try_get("card_id")?,
            foil: row.try_get("foil")?,
            finish: row.try_get("finish")?,
            border: row.try_get("border")?,
            full_art: FullArtPick::of_row(row.try_get("full_art")?, row.try_get("full_art_id")?),
            augments: row
                .try_get::<Option<Vec<String>>, _>("augments")?
                .unwrap_or_default(),
        })
    }

    pub async fn card_picks_get(t: &mut PgTx<'_>, profile_id: &str) -> Result<Vec<CardPicks>, StoreError> {
        run_as(t, Some(profile_id)).await?;
        sqlx::query(
            r#"select card_id, foil, finish, border, full_art, full_art_id, augments from public.card_cosmetic_picks
                where profile_id = $1::uuid
                order by card_id collate "C""#,
        )
        .bind(profile_id)
        .fetch_all(&mut **t)
        .await?
        .iter()
        .map(card_picks_of)
        .collect()
    }

    pub async fn wardrobes_get(
        t: &mut PgTx<'_>,
        profile_ids: &[String],
        card_ids: &[String],
    ) -> Result<Vec<Wardrobe>, StoreError> {
        run_as(t, None).await?;
        // A non-uuid id names no account and Postgres would refuse it.
        let ids: Vec<&str> = profile_ids
            .iter()
            .map(String::as_str)
            .filter(|id| is_uuid(id))
            .collect();
        let mut held: BTreeMap<String, Wardrobe> = BTreeMap::new();
        let cards = sqlx::query(
            r#"select profile_id, card_id, cosmetic_id from public.card_cosmetics
                where profile_id = any($1::uuid[]) and card_id = any($2::text[])
                order by card_id collate "C", cosmetic_id collate "C""#,
        )
        .bind(&ids)
        .bind(card_ids)
        .fetch_all(&mut **t)
        .await?;
        for row in &cards {
            let owned = &mut held.entry(uuid_text(row, "profile_id")?).or_default().owned;
            owned.cards.push(CardCosmetic {
                card_id: row.try_get("card_id")?,
                cosmetic_id: row.try_get("cosmetic_id")?,
            });
        }
        let account = sqlx::query(
            r#"select profile_id, cosmetic_id from public.account_cosmetics
                where profile_id = any($1::uuid[])
                order by cosmetic_id collate "C""#,
        )
        .bind(&ids)
        .fetch_all(&mut **t)
        .await?;
        for row in &account {
            let owned = &mut held.entry(uuid_text(row, "profile_id")?).or_default().owned;
            owned.account.push(row.try_get("cosmetic_id")?);
        }
        for settings in player_settings_get_many(t, &ids).await? {
            let wardrobe = held.entry(settings.profile_id.clone()).or_default();
            wardrobe.settings = Some(settings);
        }
        let picks = sqlx::query(
            r#"select profile_id, card_id, foil, finish, border, full_art, full_art_id, augments
                 from public.card_cosmetic_picks
                where profile_id = any($1::uuid[]) and card_id = any($2::text[])
                order by card_id collate "C""#,
        )
        .bind(&ids)
        .bind(card_ids)
        .fetch_all(&mut **t)
        .await?;
        for row in &picks {
            let wardrobe = held.entry(uuid_text(row, "profile_id")?).or_default();
            wardrobe.cards.push(card_picks_of(row)?);
        }
        Ok(profile_ids
            .iter()
            .map(|id| held.get(id).cloned().unwrap_or_default())
            .collect())
    }

    pub async fn card_picks_put(
        t: &mut PgTx<'_>,
        profile_id: &str,
        picks: &CardPicks,
        at: i64,
    ) -> Result<(), StoreError> {
        run_as(t, Some(profile_id)).await?;
        if picks.is_empty() {
            sqlx::query(
                "delete from public.card_cosmetic_picks where profile_id = $1::uuid and card_id = $2::text",
            )
            .bind(profile_id)
            .bind(picks.card_id.as_str())
            .execute(&mut **t)
            .await?;
            return Ok(());
        }
        sqlx::query(
            "insert into public.card_cosmetic_picks (profile_id, card_id, foil, finish, border, full_art, updated_at, full_art_id, augments)
             values ($1::uuid, $2::text, $3::text, $4::text, $5::text, $6::boolean,
                     to_timestamp($7::double precision / 1000.0), $8::text, $9::text[])
             on conflict (profile_id, card_id) do update
                set foil = excluded.foil, finish = excluded.finish, border = excluded.border,
                    full_art = excluded.full_art, full_art_id = excluded.full_art_id,
                    augments = excluded.augments, updated_at = excluded.updated_at",
        )
        .bind(profile_id)
        .bind(picks.card_id.as_str())
        .bind(picks.foil.as_deref())
        .bind(picks.finish.as_deref())
        .bind(picks.border.as_deref())
        .bind(picks.full_art.as_ref().map(FullArtPick::prints))
        .bind(at)
        .bind(picks.full_art.as_ref().and_then(FullArtPick::id))
        .bind(augments_of(picks))
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn card_picks_upload(
        t: &mut PgTx<'_>,
        profile_id: &str,
        picks: &[CardPicks],
        at: i64,
    ) -> Result<u64, StoreError> {
        run_as(t, Some(profile_id)).await?;
        let mut written = 0;
        for card in picks.iter().filter(|card| !card.is_empty()) {
            written += sqlx::query(
                "insert into public.card_cosmetic_picks (profile_id, card_id, foil, finish, border, full_art, updated_at, full_art_id, augments)
                 values ($1::uuid, $2::text, $3::text, $4::text, $5::text, $6::boolean,
                         to_timestamp($7::double precision / 1000.0), $8::text, $9::text[])
                 on conflict (profile_id, card_id) do nothing",
            )
            .bind(profile_id)
            .bind(card.card_id.as_str())
            .bind(card.foil.as_deref())
            .bind(card.finish.as_deref())
            .bind(card.border.as_deref())
            .bind(card.full_art.as_ref().map(FullArtPick::prints))
            .bind(at)
            .bind(card.full_art.as_ref().and_then(FullArtPick::id))
            .bind(augments_of(card))
            .execute(&mut **t)
            .await?
            .rows_affected();
        }
        Ok(written)
    }

    pub async fn cosmetic_owners(t: &mut PgTx<'_>) -> Result<Vec<CosmeticOwners>, StoreError> {
        run_as(t, None).await?;
        sqlx::query(
            r#"with held as (
                 select c.profile_id, c.card_id, c.cosmetic_id from public.card_cosmetics c
                 union all
                 select a.profile_id, null, a.cosmetic_id from public.account_cosmetics a
               ), owners as (
                 select h.cosmetic_id, h.card_id, count(distinct h.profile_id)::bigint as owners
                   from held h
                   join public.profiles p on p.id = h.profile_id and p.kind = 'human'
                  group by h.cosmetic_id, h.card_id
               ), firsts as (
                 select g.cosmetic_id, g.card_id, min(g.at) as first_at
                   from public.cosmetic_grants g
                   join public.profiles p on p.id = g.profile_id and p.kind = 'human'
                  where g.delta > 0
                  group by g.cosmetic_id, g.card_id
               )
               select o.cosmetic_id, o.card_id, o.owners, f.first_at
                 from owners o
                 left join firsts f
                   on f.cosmetic_id = o.cosmetic_id and f.card_id is not distinct from o.card_id
                order by o.cosmetic_id collate "C", o.card_id collate "C" nulls first"#,
        )
        .fetch_all(&mut **t)
        .await?
        .iter()
        .map(|row| -> Result<CosmeticOwners, StoreError> {
            let first_at: Option<OffsetDateTime> = row.try_get("first_at")?;
            Ok(CosmeticOwners {
                cosmetic_id: row.try_get("cosmetic_id")?,
                card_id: row.try_get("card_id")?,
                owners: row.try_get("owners")?,
                first_granted_at: first_at.map(ms_of),
            })
        })
        .collect()
    }

    /// A transaction-scoped advisory lock on the account's id, as `db::pg::USERNAME_LOCK_SQL` takes
    /// one on a username: released by the commit or the rollback.
    pub async fn lock_account(t: &mut PgTx<'_>, profile_id: &str) -> Result<(), StoreError> {
        run_as(t, Some(profile_id)).await?;
        sqlx::query("select pg_advisory_xact_lock(hashtextextended('jackioh.economy:' || $1::text, 0))")
            .bind(profile_id)
            .execute(&mut **t)
            .await?;
        Ok(())
    }

    /// `unnest` answers the ids in the array's order, so they are locked in it.
    pub async fn lock_accounts(t: &mut PgTx<'_>, profile_ids: &[&str]) -> Result<(), StoreError> {
        run_as(t, None).await?;
        sqlx::query(
            "select pg_advisory_xact_lock(hashtextextended('jackioh.economy:' || id, 0))
               from unnest($1::text[]) as id",
        )
        .bind(profile_ids)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn payout_reads(
        t: &mut PgTx<'_>,
        profile_ids: &[&str],
        from: i64,
        until: i64,
    ) -> Result<Vec<(i64, Vec<SetTrack>)>, StoreError> {
        run_as(t, None).await?;
        let rows: Vec<(i64, String)> = sqlx::query_as(
            r#"select (select coalesce(sum(g.delta), 0)::bigint from public.jlore_grants g
                        where g.profile_id = p.id and g.reason = $2::text
                          and g.at >= to_timestamp($3::double precision / 1000.0)
                          and g.at < to_timestamp($4::double precision / 1000.0)),
                      (select coalesce(jsonb_agg(jsonb_build_object(
                                'setId', s.set_id, 'xp', s.xp, 'level', s.level,
                                'rewardsClaimed', s.rewards_claimed) order by s.set_id collate "C"), '[]')::text
                         from public.set_tracks s where s.profile_id = p.id)
                 from unnest($1::uuid[]) with ordinality as p(id, n) order by p.n"#,
        )
        .bind(profile_ids)
        .bind(literal(&JloreReason::Game)?)
        .bind(from)
        .bind(until)
        .fetch_all(&mut **t)
        .await?;
        rows.into_iter()
            .map(|(paid, tracks)| Ok((paid, serde_json::from_str(&tracks)?)))
            .collect()
    }

    /// A held track is updated and an absent one inserted, apart for `jlore_grant`'s reason. The accounts are
    /// locked, so none comes to hold one in between.
    pub async fn payouts_write(t: &mut PgTx<'_>, payouts: &Payouts) -> Result<(), StoreError> {
        run_as(t, None).await?;
        sqlx::query(
            r#"with jlore as (
                 select * from rows from (jsonb_to_recordset($1::jsonb)
                     as ("profileId" uuid, delta bigint, reason text, reference text, dev boolean,
                         at double precision)) with ordinality
                   as g(profile_id, delta, reason, ref, dev, at, n)
               ), items as (
                 select * from rows from (jsonb_to_recordset($2::jsonb)
                     as ("profileId" uuid, item text, key text, delta bigint, reason text, reference text,
                         dev boolean, at double precision)) with ordinality
                   as g(profile_id, item, key, delta, reason, ref, dev, at, n)
               ), tracks as (
                 select * from rows from (jsonb_to_recordset($3::jsonb)
                     as ("profileId" uuid, "setId" text, xp bigint, levels bigint, rewards bigint, reason text,
                         reference text, dev boolean, at double precision)) with ordinality
                   as g(profile_id, set_id, xp, levels, rewards, reason, ref, dev, at, n)
               ), moves as (
                 select profile_id, set_id, sum(xp)::bigint as xp, sum(levels)::bigint as levels,
                        sum(rewards)::bigint as rewards
                   from tracks group by profile_id, set_id
               ), wallets as (
                 insert into public.wallets (profile_id, jlore)
                 select profile_id, sum(delta)::bigint from jlore group by profile_id
                 on conflict (profile_id) do update set jlore = public.wallets.jlore + excluded.jlore
               ), counts as (
                 insert into public.inventory (profile_id, item, key, count)
                 select profile_id, item, key, sum(delta)::bigint from items group by profile_id, item, key
                 on conflict (profile_id, item, key)
                 do update set count = public.inventory.count + excluded.count
               ), moved as (
                 update public.set_tracks s
                    set xp = s.xp + m.xp, level = s.level + m.levels,
                        rewards_claimed = s.rewards_claimed + m.rewards
                   from moves m where s.profile_id = m.profile_id and s.set_id = m.set_id
               ), begun as (
                 insert into public.set_tracks (profile_id, set_id, xp, level, rewards_claimed)
                 select profile_id, set_id, xp, $4::bigint + levels, rewards from moves m
                  where not exists (select from public.set_tracks s
                                     where s.profile_id = m.profile_id and s.set_id = m.set_id)
               ), jlore_rows as (
                 insert into public.jlore_grants (profile_id, delta, reason, ref, dev, at)
                 select profile_id, delta, reason, ref, dev, to_timestamp(at / 1000.0) from jlore order by n
               ), item_rows as (
                 insert into public.inventory_grants (profile_id, item, key, delta, reason, ref, dev, at)
                 select profile_id, item, key, delta, reason, ref, dev, to_timestamp(at / 1000.0)
                   from items order by n
               )
               insert into public.set_track_grants (profile_id, set_id, xp, levels, rewards, reason, ref, dev, at)
               select profile_id, set_id, xp, levels, rewards, reason, ref, dev, to_timestamp(at / 1000.0)
                 from tracks order by n"#,
        )
        .bind(serde_json::to_string(&payouts.jlore)?)
        .bind(serde_json::to_string(&payouts.items)?)
        .bind(serde_json::to_string(&payouts.tracks)?)
        .bind(SET_TRACK_FIRST_LEVEL)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn ledger_get(t: &mut PgTx<'_>, profile_id: &str) -> Result<EconomyLedger, StoreError> {
        run_as(t, Some(profile_id)).await?;
        let rows = |sql: &'static str| sqlx::query(sql).bind(profile_id.to_string());
        let jlore = rows(
            "select delta, reason, ref, dev, at from public.jlore_grants
              where profile_id = $1::uuid order by id",
        )
        .fetch_all(&mut **t)
        .await?
        .iter()
        .map(|row| -> Result<JloreGrant, StoreError> {
            Ok(JloreGrant {
                profile_id: profile_id.to_string(),
                delta: row.try_get("delta")?,
                reason: from_literal(row.try_get("reason")?)?,
                reference: row.try_get("ref")?,
                dev: row.try_get("dev")?,
                at: at_of(row)?,
            })
        })
        .collect::<Result<Vec<_>, StoreError>>()?;
        let inventory = rows(
            "select item, key, delta, reason, ref, dev, at from public.inventory_grants
              where profile_id = $1::uuid order by id",
        )
        .fetch_all(&mut **t)
        .await?
        .iter()
        .map(|row| -> Result<InventoryGrant, StoreError> {
            Ok(InventoryGrant {
                profile_id: profile_id.to_string(),
                item: from_literal(row.try_get("item")?)?,
                key: row.try_get("key")?,
                delta: row.try_get("delta")?,
                reason: from_literal(row.try_get("reason")?)?,
                reference: row.try_get("ref")?,
                dev: row.try_get("dev")?,
                at: at_of(row)?,
            })
        })
        .collect::<Result<Vec<_>, StoreError>>()?;
        let counters = rows(
            "select counter, pack, delta, reason, ref, dev, at from public.economy_counter_grants
              where profile_id = $1::uuid order by id",
        )
        .fetch_all(&mut **t)
        .await?
        .iter()
        .map(|row| -> Result<CounterGrant, StoreError> {
            Ok(CounterGrant {
                profile_id: profile_id.to_string(),
                counter: from_literal(row.try_get("counter")?)?,
                pack: row.try_get("pack")?,
                delta: row.try_get("delta")?,
                reason: from_literal(row.try_get("reason")?)?,
                reference: row.try_get("ref")?,
                dev: row.try_get("dev")?,
                at: at_of(row)?,
            })
        })
        .collect::<Result<Vec<_>, StoreError>>()?;
        let tracks = rows(
            "select set_id, xp, levels, rewards, reason, ref, dev, at from public.set_track_grants
              where profile_id = $1::uuid order by id",
        )
        .fetch_all(&mut **t)
        .await?
        .iter()
        .map(|row| -> Result<TrackGrant, StoreError> {
            Ok(TrackGrant {
                profile_id: profile_id.to_string(),
                set_id: row.try_get("set_id")?,
                xp: row.try_get("xp")?,
                levels: row.try_get("levels")?,
                rewards: row.try_get("rewards")?,
                reason: from_literal(row.try_get("reason")?)?,
                reference: row.try_get("ref")?,
                dev: row.try_get("dev")?,
                at: at_of(row)?,
            })
        })
        .collect::<Result<Vec<_>, StoreError>>()?;
        let quests = rows(
            "select quest_id, change, progress, reason, ref, dev, at from public.quest_grants
              where profile_id = $1::uuid order by id",
        )
        .fetch_all(&mut **t)
        .await?
        .iter()
        .map(|row| -> Result<QuestGrant, StoreError> {
            Ok(QuestGrant {
                profile_id: profile_id.to_string(),
                quest_id: row.try_get("quest_id")?,
                change: from_literal(row.try_get("change")?)?,
                progress: row.try_get("progress")?,
                reason: from_literal(row.try_get("reason")?)?,
                reference: row.try_get("ref")?,
                dev: row.try_get("dev")?,
                at: at_of(row)?,
            })
        })
        .collect::<Result<Vec<_>, StoreError>>()?;
        let cosmetics = rows(
            "select card_id, cosmetic_id, delta, reason, ref, dev, at from public.cosmetic_grants
              where profile_id = $1::uuid order by id",
        )
        .fetch_all(&mut **t)
        .await?
        .iter()
        .map(|row| -> Result<CosmeticGrant, StoreError> {
            Ok(CosmeticGrant {
                profile_id: profile_id.to_string(),
                card_id: row.try_get("card_id")?,
                cosmetic_id: row.try_get("cosmetic_id")?,
                delta: row.try_get("delta")?,
                reason: from_literal(row.try_get("reason")?)?,
                reference: row.try_get("ref")?,
                dev: row.try_get("dev")?,
                at: at_of(row)?,
            })
        })
        .collect::<Result<Vec<_>, StoreError>>()?;
        let fleet = rows(
            "select xp, levels, reason, ref, dev, at from public.fleet_track_grants
              where profile_id = $1::uuid order by id",
        )
        .fetch_all(&mut **t)
        .await?
        .iter()
        .map(|row| -> Result<FleetGrant, StoreError> {
            Ok(FleetGrant {
                profile_id: profile_id.to_string(),
                xp: row.try_get("xp")?,
                levels: row.try_get("levels")?,
                reason: from_literal(row.try_get("reason")?)?,
                reference: row.try_get("ref")?,
                dev: row.try_get("dev")?,
                at: at_of(row)?,
            })
        })
        .collect::<Result<Vec<_>, StoreError>>()?;
        Ok(EconomyLedger {
            jlore,
            inventory,
            counters,
            tracks,
            quests,
            cosmetics,
            fleet,
        })
    }

    /// Migration 0047's `setup` and 0071's `claim` cross as text cast to `jsonb`, and read back as text.
    pub async fn practice_seed_insert(t: &mut PgTx<'_>, seed: &PracticeSeed) -> Result<(), StoreError> {
        run_as(t, Some(seed.profile_id.as_str())).await?;
        let claim = seed.claim.as_ref().map(serde_json::to_string).transpose()?;
        let outcome = seed
            .settled
            .as_ref()
            .map(|settled| literal(&settled.outcome))
            .transpose()?;
        let answer = seed
            .settled
            .as_ref()
            .and_then(|settled| settled.answer.as_ref())
            .map(serde_json::to_string)
            .transpose()?;
        sqlx::query(
            "insert into public.practice_seeds
                    (seed, profile_id, setup, issued_at, claimed_at, claim, settled, settled_at, answer)
             values ($1::text, $2::uuid, $3::jsonb, to_timestamp($4::double precision / 1000.0),
                     case when $5::double precision is null then null
                          else to_timestamp($5::double precision / 1000.0) end,
                     $6::jsonb, $7::text,
                     case when $8::double precision is null then null
                          else to_timestamp($8::double precision / 1000.0) end, $9::jsonb)",
        )
        .bind(seed.seed.as_str())
        .bind(seed.profile_id.as_str())
        .bind(serde_json::to_string(&seed.setup)?)
        .bind(seed.issued_at)
        .bind(seed.claimed_at)
        .bind(claim)
        .bind(outcome)
        .bind(seed.settled.as_ref().map(|settled| settled.at))
        .bind(answer)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    /// A row of `setup::text as setup, issued_at, claimed_at, claim::text as claim, settled,
    /// settled_at, answer::text as answer` as the seed `seed` of `profile_id`.
    fn practice_seed_of(row: &PgRow, seed: String, profile_id: String) -> Result<PracticeSeed, StoreError> {
        let setup: String = row.try_get("setup")?;
        let claimed_at: Option<OffsetDateTime> = row.try_get("claimed_at")?;
        let claim: Option<String> = row.try_get("claim")?;
        let outcome: Option<String> = row.try_get("settled")?;
        let settled_at: Option<OffsetDateTime> = row.try_get("settled_at")?;
        let answer: Option<String> = row.try_get("answer")?;
        let settled = match (outcome, settled_at) {
            (Some(outcome), Some(at)) => Some(PracticeSettled {
                outcome: from_literal(outcome)?,
                at: ms_of(at),
                answer: answer.map(|answer| serde_json::from_str(&answer)).transpose()?,
            }),
            _ => None,
        };
        Ok(PracticeSeed {
            seed,
            profile_id,
            setup: serde_json::from_str(&setup)?,
            issued_at: ms_of(row.try_get("issued_at")?),
            claimed_at: claimed_at.map(ms_of),
            claim: claim
                .map(|claim| serde_json::from_str::<PracticeClaim>(&claim))
                .transpose()?,
            settled,
        })
    }

    pub async fn practice_seed_get(
        t: &mut PgTx<'_>,
        profile_id: &str,
        seed: &str,
    ) -> Result<Option<PracticeSeed>, StoreError> {
        run_as(t, Some(profile_id)).await?;
        let row = sqlx::query(
            "select setup::text as setup, issued_at, claimed_at, claim::text as claim, settled, settled_at,
                    answer::text as answer
               from public.practice_seeds
              where seed = $1::text and profile_id = $2::uuid",
        )
        .bind(seed)
        .bind(profile_id)
        .fetch_optional(&mut **t)
        .await?;
        row.map(|row| practice_seed_of(&row, seed.to_string(), profile_id.to_string()))
            .transpose()
    }

    /// One statement: the row changes only while it is unclaimed.
    pub async fn practice_seed_claim(
        t: &mut PgTx<'_>,
        profile_id: &str,
        seed: &str,
        at: i64,
        claim: &PracticeClaim,
    ) -> Result<bool, StoreError> {
        run_as(t, Some(profile_id)).await?;
        let done = sqlx::query(
            "update public.practice_seeds
                set claimed_at = to_timestamp($3::double precision / 1000.0), claim = $4::jsonb
              where seed = $1::text and profile_id = $2::uuid and claimed_at is null",
        )
        .bind(seed)
        .bind(profile_id)
        .bind(at)
        .bind(serde_json::to_string(claim)?)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    /// One statement: the row changes only while it is claimed and unsettled. A second settle of
    /// the row waits on the first's row lock, then finds it settled and changes nothing.
    pub async fn practice_seed_settle(
        t: &mut PgTx<'_>,
        profile_id: &str,
        seed: &str,
        outcome: PracticeOutcome,
        at: i64,
    ) -> Result<bool, StoreError> {
        run_as(t, Some(profile_id)).await?;
        let done = sqlx::query(
            "update public.practice_seeds
                set settled = $3::text, settled_at = to_timestamp($4::double precision / 1000.0),
                    claim = null
              where seed = $1::text and profile_id = $2::uuid
                and claimed_at is not null and settled_at is null",
        )
        .bind(seed)
        .bind(profile_id)
        .bind(literal(&outcome)?)
        .bind(at)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    pub async fn practice_seed_answer(
        t: &mut PgTx<'_>,
        profile_id: &str,
        seed: &str,
        answer: &serde_json::Value,
    ) -> Result<bool, StoreError> {
        run_as(t, Some(profile_id)).await?;
        let done = sqlx::query(
            "update public.practice_seeds set answer = $3::jsonb
              where seed = $1::text and profile_id = $2::uuid
                and settled_at is not null and answer is null",
        )
        .bind(seed)
        .bind(profile_id)
        .bind(serde_json::to_string(answer)?)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    /// Every profile's rows, so it runs as no subject: `service_role` bypasses RLS. Migration
    /// 0071's partial index `practice_seeds_unsettled` serves it.
    pub async fn practice_seeds_unsettled(
        t: &mut PgTx<'_>,
        claimed_before: i64,
    ) -> Result<Vec<PracticeSeed>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(
            "select seed, profile_id::text as profile_id, setup::text as setup, issued_at, claimed_at,
                    claim::text as claim, settled, settled_at, answer::text as answer
               from public.practice_seeds
              where claim is not null and settled_at is null
                and claimed_at < to_timestamp($1::double precision / 1000.0)
              order by claimed_at, seed collate \"C\"",
        )
        .bind(claimed_before)
        .fetch_all(&mut **t)
        .await?;
        rows.iter()
            .map(|row| practice_seed_of(row, row.try_get("seed")?, row.try_get("profile_id")?))
            .collect()
    }

    /// One statement: the row goes only while it is unclaimed.
    pub async fn practice_seed_release(
        t: &mut PgTx<'_>,
        profile_id: &str,
        seed: &str,
    ) -> Result<bool, StoreError> {
        run_as(t, Some(profile_id)).await?;
        let done = sqlx::query(
            "delete from public.practice_seeds where seed = $1::text and profile_id = $2::uuid and claimed_at is null",
        )
        .bind(seed)
        .bind(profile_id)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    pub async fn practice_seeds_open(
        t: &mut PgTx<'_>,
        profile_id: &str,
        issued_since: i64,
    ) -> Result<i64, StoreError> {
        run_as(t, Some(profile_id)).await?;
        let open: i64 = sqlx::query_scalar(
            "select count(*) from public.practice_seeds
              where profile_id = $1::uuid
                and issued_at >= to_timestamp($2::double precision / 1000.0)
                and (claimed_at is null or (claim is not null and settled_at is null))",
        )
        .bind(profile_id)
        .bind(issued_since)
        .fetch_one(&mut **t)
        .await?;
        Ok(open)
    }

    pub async fn practice_seeds_prune(
        t: &mut PgTx<'_>,
        profile_id: &str,
        issued_before: i64,
    ) -> Result<(), StoreError> {
        run_as(t, Some(profile_id)).await?;
        sqlx::query(
            "delete from public.practice_seeds
              where profile_id = $1::uuid and issued_at < to_timestamp($2::double precision / 1000.0)
                and (claim is null or settled_at is not null)",
        )
        .bind(profile_id)
        .bind(issued_before)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    /// R4317001: the prune's rows of every profile, so it runs as no subject: `service_role` bypasses RLS.
    pub async fn practice_seeds_purge(t: &mut PgTx<'_>, issued_before: i64) -> Result<u64, StoreError> {
        run_as(t, None).await?;
        let done = sqlx::query(
            "delete from public.practice_seeds
              where issued_at < to_timestamp($1::double precision / 1000.0)
                and (claim is null or settled_at is not null)",
        )
        .bind(issued_before)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected())
    }

    /// One statement, adding to the day's row or writing it; no profile's row, so it runs as no subject.
    pub async fn practice_claim_count(
        t: &mut PgTx<'_>,
        bucket: ClaimBucket,
        at: i64,
    ) -> Result<(), StoreError> {
        run_as(t, None).await?;
        sqlx::query(
            "insert into public.practice_claim_counts as counts (day, outcome, count)
             values ($1::date, $2::text, 1)
             on conflict (day, outcome) do update set count = counts.count + 1",
        )
        .bind(day_of(at))
        .bind(bucket.name())
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    /// The day reads back through `to_char`, since `date::text` follows the session's DateStyle.
    pub async fn practice_claim_counts(t: &mut PgTx<'_>) -> Result<Vec<PracticeClaimCount>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(
            "select to_char(day, 'YYYY-MM-DD') as day, outcome, count
               from public.practice_claim_counts
              order by day, outcome collate \"C\"",
        )
        .fetch_all(&mut **t)
        .await?;
        rows.iter()
            .map(|row| -> Result<PracticeClaimCount, StoreError> {
                Ok(PracticeClaimCount {
                    day: row.try_get("day")?,
                    outcome: row.try_get("outcome")?,
                    count: row.try_get("count")?,
                })
            })
            .collect()
    }

    /// `body` crosses as text cast to `jsonb`, and reads back as text.
    pub async fn idempotency_get(
        t: &mut PgTx<'_>,
        profile_id: &str,
        key: &str,
    ) -> Result<Option<IdempotencyRow>, StoreError> {
        run_as(t, Some(profile_id)).await?;
        let row = sqlx::query(
            "select route, body_hash, status::bigint as status, body::text as body, created_at
               from public.idempotency_keys
              where profile_id = $1::uuid and key = $2::uuid",
        )
        .bind(profile_id)
        .bind(key)
        .fetch_optional(&mut **t)
        .await?;
        row.map(|row| -> Result<IdempotencyRow, StoreError> {
            let body: String = row.try_get("body")?;
            Ok(IdempotencyRow {
                profile_id: profile_id.to_string(),
                key: key.to_string(),
                route: row.try_get("route")?,
                body_hash: row.try_get("body_hash")?,
                status: row.try_get("status")?,
                body: serde_json::from_str(&body)?,
                created_at: ms_of(row.try_get("created_at")?),
            })
        })
        .transpose()
    }

    pub async fn idempotency_put(t: &mut PgTx<'_>, row: &IdempotencyRow) -> Result<(), StoreError> {
        run_as(t, Some(row.profile_id.as_str())).await?;
        sqlx::query(
            "insert into public.idempotency_keys (profile_id, key, route, body_hash, status, body, created_at)
             values ($1::uuid, $2::uuid, $3::text, $4::text, $5::smallint, $6::jsonb,
                     to_timestamp($7::double precision / 1000.0))",
        )
        .bind(row.profile_id.as_str())
        .bind(row.key.as_str())
        .bind(row.route.as_str())
        .bind(row.body_hash.as_str())
        .bind(row.status)
        .bind(serde_json::to_string(&row.body)?)
        .bind(row.created_at)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    /// Every profile's rows, so it runs as no subject: `service_role` bypasses RLS.
    pub async fn idempotency_sweep(t: &mut PgTx<'_>, created_before: i64) -> Result<u64, StoreError> {
        run_as(t, None).await?;
        let done = sqlx::query(
            "delete from public.idempotency_keys
              where created_at < to_timestamp($1::double precision / 1000.0)",
        )
        .bind(created_before)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected())
    }

    pub async fn news_claims_get(t: &mut PgTx<'_>, profile_id: &str) -> Result<Vec<String>, StoreError> {
        run_as(t, Some(profile_id)).await?;
        let ids: Vec<String> = sqlx::query_scalar(
            r#"select news_id from public.news_claims where profile_id = $1::uuid order by news_id collate "C""#,
        )
        .bind(profile_id)
        .fetch_all(&mut **t)
        .await?;
        Ok(ids)
    }

    /// One statement: the key's conflict writes nothing, and says so.
    pub async fn news_claim(
        t: &mut PgTx<'_>,
        profile_id: &str,
        news_id: &str,
        at: i64,
    ) -> Result<bool, StoreError> {
        run_as(t, Some(profile_id)).await?;
        let done = sqlx::query(
            "insert into public.news_claims (profile_id, news_id, claimed_at)
             values ($1::uuid, $2::text, to_timestamp($3::double precision / 1000.0))
             on conflict (profile_id, news_id) do nothing",
        )
        .bind(profile_id)
        .bind(news_id)
        .bind(at)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    /// One statement for every id (`unnest`): a conflict writes nothing; the ids written come back in
    /// the order given.
    pub async fn news_claim_all(
        t: &mut PgTx<'_>,
        profile_id: &str,
        news_ids: &[String],
        at: i64,
    ) -> Result<Vec<String>, StoreError> {
        run_as(t, Some(profile_id)).await?;
        let written: Vec<String> = sqlx::query_scalar(
            "insert into public.news_claims (profile_id, news_id, claimed_at)
             select $1::uuid, news_id, to_timestamp($3::double precision / 1000.0)
               from unnest($2::text[]) as n(news_id)
             on conflict (profile_id, news_id) do nothing
             returning news_id",
        )
        .bind(profile_id)
        .bind(news_ids)
        .bind(at)
        .fetch_all(&mut **t)
        .await?;
        Ok(news_ids
            .iter()
            .filter(|news_id| written.contains(news_id))
            .cloned()
            .collect())
    }

    pub async fn card_proficiency_get(
        t: &mut PgTx<'_>,
        profile_id: &str,
    ) -> Result<Vec<CardProficiency>, StoreError> {
        run_as(t, Some(profile_id)).await?;
        sqlx::query(
            r#"select card_id, plays, level, stamp from public.card_proficiency
                where profile_id = $1::uuid
                order by card_id collate "C""#,
        )
        .bind(profile_id)
        .fetch_all(&mut **t)
        .await?
        .iter()
        .map(|row| {
            Ok(CardProficiency {
                card_id: row.try_get("card_id")?,
                plays: row.try_get("plays")?,
                level: row.try_get("level")?,
                stamp: row.try_get("stamp")?,
            })
        })
        .collect()
    }

    /// One statement for every row (`unnest`): a held row's plays and level are replaced, its stamp
    /// kept; migration 0081's stamp check refuses a level below it, rolling back the statement.
    pub async fn card_proficiency_put(
        t: &mut PgTx<'_>,
        profile_id: &str,
        rows: &[CardProficiency],
        at: i64,
    ) -> Result<(), StoreError> {
        if rows.is_empty() {
            return Ok(());
        }
        run_as(t, Some(profile_id)).await?;
        let cards: Vec<&str> = rows.iter().map(|row| row.card_id.as_str()).collect();
        let plays: Vec<i64> = rows.iter().map(|row| row.plays).collect();
        let levels: Vec<i64> = rows.iter().map(|row| row.level).collect();
        sqlx::query(
            "insert into public.card_proficiency (profile_id, card_id, plays, level, updated_at)
             select $1::uuid, r.card_id, r.plays, r.level, to_timestamp($5::double precision / 1000.0)
               from unnest($2::text[], $3::int8[], $4::int8[]) as r(card_id, plays, level)
             on conflict (profile_id, card_id) do update
                set plays = excluded.plays, level = excluded.level, updated_at = excluded.updated_at",
        )
        .bind(profile_id)
        .bind(cards)
        .bind(plays)
        .bind(levels)
        .bind(at)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    /// One statement: the row's level is checked where it is written, so no read races it.
    pub async fn card_proficiency_stamp(
        t: &mut PgTx<'_>,
        profile_id: &str,
        card_id: &str,
        stamp: Option<i64>,
        at: i64,
    ) -> Result<bool, StoreError> {
        run_as(t, Some(profile_id)).await?;
        let done = sqlx::query(
            "update public.card_proficiency
                set stamp = $3::bigint, updated_at = to_timestamp($4::double precision / 1000.0)
              where profile_id = $1::uuid and card_id = $2::text
                and ($3::bigint is null or $3::bigint <= level)",
        )
        .bind(profile_id)
        .bind(card_id)
        .bind(stamp)
        .bind(at)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected() == 1)
    }
}

// The in-memory fake (`FakeTables::economy`)

mod fake {
    use super::Wardrobe;
    use super::{
        CardCosmetic, CardPicks, CardProficiency, CosmeticGrant, CosmeticOwners, CounterEntry, CounterGrant,
        EconomyLedger, EconomyReason, EconomyTables, FleetGrant, FleetTrack, GameJloreTotals, HeldQuest,
        IdempotencyRow, InventoryEntry, InventoryGrant, JloreGrant, JloreReason, NewsClaim, OwnedCosmetics,
        Payouts, PracticeClaim, PracticeClaimCount, PracticeOutcome, PracticeSeed, PracticeSettled,
        QuestBook, QuestChange, QuestGrant, SetTrack, TrackGrant, count_after, fleet_after, literal, refused,
        track_after,
    };
    use crate::admin::daily::day_of;
    use crate::db::fake::FakeTx;
    use crate::db::store::ProfileKind;
    use crate::db::store::StoreError;
    use crate::economy::practice::ClaimBucket;

    /// The unit fake's two seams (`db::fake`'s `call`): its fault-injection hook, then its race hook,
    /// each told the method's name.
    fn call<'t>(f: &'t mut FakeTx<'_>, method: &str) -> Result<&'t mut EconomyTables, StoreError> {
        crate::db::fake::call(f, method)?;
        Ok(&mut f.tables().economy)
    }

    /// `rows` sorted as Postgres's `order by … collate "C"` sorts them: by `key`'s bytes.
    fn sorted_by<T, K: Ord>(mut rows: Vec<T>, key: impl Fn(&T) -> K) -> Vec<T> {
        // Each row's key is made once: an account may hold tens of thousands of cosmetics.
        rows.sort_by_cached_key(|row| key(row));
        rows
    }

    pub fn jlore_get(f: &mut FakeTx<'_>, profile_id: &str) -> Result<i64, StoreError> {
        let tables = call(f, "economy.wallets.get")?;
        Ok(tables
            .wallets
            .iter()
            .find(|(owner, _)| owner == profile_id)
            .map_or(0, |(_, jlore)| *jlore))
    }

    pub fn jlore_grant(f: &mut FakeTx<'_>, grant: &JloreGrant) -> Result<Option<i64>, StoreError> {
        Ok(add_jlore(call(f, "economy.wallets.grant")?, grant))
    }

    /// One call for the lot, as Postgres's one statement.
    pub fn jlore_grant_all(f: &mut FakeTx<'_>, grants: &[JloreGrant]) -> Result<(), StoreError> {
        let tables = call(f, "economy.wallets.grantAll")?;
        for grant in grants {
            add_jlore(tables, grant);
        }
        Ok(())
    }

    /// One grant, as `Tx::economy_jlore_grant` writes it.
    fn add_jlore(tables: &mut EconomyTables, grant: &JloreGrant) -> Option<i64> {
        let held = tables
            .wallets
            .iter_mut()
            .find(|(owner, _)| *owner == grant.profile_id);
        let jlore = count_after(held.as_ref().map(|(_, jlore)| *jlore), grant.delta)?;
        match held {
            Some((_, held)) => *held = jlore,
            None => tables.wallets.push((grant.profile_id.clone(), jlore)),
        }
        tables.jlore_grants.push(grant.clone());
        Some(jlore)
    }

    pub fn game_jlore_totals(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        from: i64,
        until: i64,
        reference: &str,
    ) -> Result<GameJloreTotals, StoreError> {
        let tables = call(f, "economy.wallets.gameTotals")?;
        Ok(game_jlore_of(tables, profile_id, from, until, reference))
    }

    fn game_jlore_of(
        tables: &EconomyTables,
        profile_id: &str,
        from: i64,
        until: i64,
        reference: &str,
    ) -> GameJloreTotals {
        let mut totals = GameJloreTotals::default();
        for grant in tables.jlore_grants.iter().filter(|grant| {
            grant.profile_id == profile_id
                && grant.reason == JloreReason::Game
                && (from..until).contains(&grant.at)
        }) {
            totals.day += grant.delta;
            if grant.reference.as_deref() == Some(reference) {
                totals.reference += grant.delta;
            }
        }
        totals
    }

    pub fn game_jlore_totals_many(
        f: &mut FakeTx<'_>,
        profile_ids: &[&str],
        from: i64,
        until: i64,
        reference: &str,
    ) -> Result<Vec<GameJloreTotals>, StoreError> {
        let tables = call(f, "economy.wallets.gameTotalsMany")?;
        Ok(profile_ids
            .iter()
            .map(|profile_id| game_jlore_of(tables, profile_id, from, until, reference))
            .collect())
    }

    pub fn inventory_get(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Vec<InventoryEntry>, StoreError> {
        let tables = call(f, "economy.inventory.get")?;
        let mut rows = Vec::new();
        for (owner, entry) in &tables.inventory {
            if owner == profile_id {
                rows.push((literal(&entry.item)?, entry.clone()));
            }
        }
        Ok(sorted_by(rows, |(item, entry)| (item.clone(), entry.key.clone()))
            .into_iter()
            .map(|(_, entry)| entry)
            .collect())
    }

    pub fn inventory_grant(f: &mut FakeTx<'_>, grant: &InventoryGrant) -> Result<Option<i64>, StoreError> {
        Ok(add_item(call(f, "economy.inventory.grant")?, grant))
    }

    /// One call for the lot, as Postgres's one statement.
    pub fn inventory_grant_all(f: &mut FakeTx<'_>, grants: &[InventoryGrant]) -> Result<(), StoreError> {
        let tables = call(f, "economy.inventory.grantAll")?;
        for grant in grants {
            add_item(tables, grant);
        }
        Ok(())
    }

    /// One grant, as `Tx::economy_inventory_grant` writes it.
    fn add_item(tables: &mut EconomyTables, grant: &InventoryGrant) -> Option<i64> {
        let held = tables.inventory.iter_mut().find(|(owner, entry)| {
            *owner == grant.profile_id && entry.item == grant.item && entry.key == grant.key
        });
        let count = count_after(held.as_ref().map(|(_, entry)| entry.count), grant.delta)?;
        match held {
            Some((_, entry)) => entry.count = count,
            None => tables.inventory.push((
                grant.profile_id.clone(),
                InventoryEntry {
                    item: grant.item,
                    key: grant.key.clone(),
                    count,
                },
            )),
        }
        tables.inventory_grants.push(grant.clone());
        Some(count)
    }

    /// One call for the lot, as Postgres's one statement: each grant in order, as one at a time would
    /// write it, and none once one finds too few held.
    pub fn inventory_write_all(f: &mut FakeTx<'_>, grants: &[InventoryGrant]) -> Result<bool, StoreError> {
        let tables = call(f, "economy.inventory.writeAll")?;
        let (inventory, rows) = (tables.inventory.clone(), tables.inventory_grants.len());
        if grants.iter().all(|grant| add_item(tables, grant).is_some()) {
            return Ok(true);
        }
        tables.inventory = inventory;
        tables.inventory_grants.truncate(rows);
        Ok(false)
    }

    pub fn counters_get(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Vec<CounterEntry>, StoreError> {
        let tables = call(f, "economy.counters.get")?;
        let mut rows = Vec::new();
        for (owner, entry) in &tables.counters {
            if owner == profile_id {
                rows.push((literal(&entry.counter)?, entry.clone()));
            }
        }
        Ok(
            sorted_by(rows, |(counter, entry)| (counter.clone(), entry.pack.clone()))
                .into_iter()
                .map(|(_, entry)| entry)
                .collect(),
        )
    }

    pub fn counters_grant(f: &mut FakeTx<'_>, grant: &CounterGrant) -> Result<Option<i64>, StoreError> {
        Ok(add_count(call(f, "economy.counters.grant")?, grant))
    }

    /// `inventory_write_all` over the counters.
    pub fn counters_write_all(f: &mut FakeTx<'_>, grants: &[CounterGrant]) -> Result<bool, StoreError> {
        let tables = call(f, "economy.counters.writeAll")?;
        let (counters, rows) = (tables.counters.clone(), tables.counter_grants.len());
        if grants.iter().all(|grant| add_count(tables, grant).is_some()) {
            return Ok(true);
        }
        tables.counters = counters;
        tables.counter_grants.truncate(rows);
        Ok(false)
    }

    /// One grant, as `Tx::economy_counters_grant` writes it.
    fn add_count(tables: &mut EconomyTables, grant: &CounterGrant) -> Option<i64> {
        let held = tables.counters.iter_mut().find(|(owner, entry)| {
            *owner == grant.profile_id && entry.counter == grant.counter && entry.pack == grant.pack
        });
        let value = count_after(held.as_ref().map(|(_, entry)| entry.value), grant.delta)?;
        match held {
            Some((_, entry)) => entry.value = value,
            None => tables.counters.push((
                grant.profile_id.clone(),
                CounterEntry {
                    counter: grant.counter,
                    pack: grant.pack.clone(),
                    value,
                },
            )),
        }
        tables.counter_grants.push(grant.clone());
        Some(value)
    }

    pub fn tracks_get(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Vec<SetTrack>, StoreError> {
        let tables = call(f, "economy.tracks.get")?;
        Ok(tracks_of(tables, profile_id))
    }

    fn tracks_of(tables: &EconomyTables, profile_id: &str) -> Vec<SetTrack> {
        let rows = tables
            .tracks
            .iter()
            .filter(|(owner, _)| owner == profile_id)
            .map(|(_, track)| track.clone())
            .collect();
        sorted_by(rows, |track: &SetTrack| track.set_id.clone())
    }

    pub fn tracks_grant(f: &mut FakeTx<'_>, grant: &TrackGrant) -> Result<Option<SetTrack>, StoreError> {
        Ok(move_track(call(f, "economy.tracks.grant")?, grant))
    }

    /// One grant, as `Tx::economy_tracks_grant` writes it.
    fn move_track(tables: &mut EconomyTables, grant: &TrackGrant) -> Option<SetTrack> {
        let held = tables
            .tracks
            .iter_mut()
            .find(|(owner, track)| *owner == grant.profile_id && track.set_id == grant.set_id);
        let next = track_after(held.as_ref().map(|(_, track)| track), grant)?;
        match held {
            Some((_, track)) => *track = next.clone(),
            None => tables.tracks.push((grant.profile_id.clone(), next.clone())),
        }
        tables.track_grants.push(grant.clone());
        Some(next)
    }

    pub fn fleet_get(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        from: i64,
        until: i64,
    ) -> Result<FleetTrack, StoreError> {
        let tables = call(f, "economy.fleet.get")?;
        let row = tables
            .fleet_tracks
            .iter()
            .find(|(owner, _)| owner == profile_id)
            .map(|(_, row)| *row)
            .unwrap_or_default();
        let xp_today = tables
            .fleet_grants
            .iter()
            .filter(|grant| {
                grant.profile_id == profile_id
                    && grant.reason == EconomyReason::Game
                    && (from..until).contains(&grant.at)
            })
            .map(|grant| grant.xp)
            .sum();
        Ok(FleetTrack {
            xp: row.xp,
            level: row.level,
            xp_today,
        })
    }

    pub fn fleet_grant(f: &mut FakeTx<'_>, grant: &FleetGrant) -> Result<bool, StoreError> {
        let tables = call(f, "economy.fleet.grant")?;
        let held = tables
            .fleet_tracks
            .iter_mut()
            .find(|(owner, _)| *owner == grant.profile_id);
        let Some(next) = fleet_after(held.as_ref().map(|(_, row)| *row), grant) else {
            return Ok(false);
        };
        match held {
            Some((_, row)) => *row = next,
            None => tables.fleet_tracks.push((grant.profile_id.clone(), next)),
        }
        tables.fleet_grants.push(grant.clone());
        Ok(true)
    }

    pub fn quests_get(f: &mut FakeTx<'_>, profile_id: &str) -> Result<QuestBook, StoreError> {
        let tables = call(f, "economy.quests.get")?;
        let held = tables
            .held_quests
            .iter()
            .filter(|(owner, _)| owner == profile_id)
            .map(|(_, quest)| quest.clone())
            .collect();
        let next_due_at = tables
            .quest_schedules
            .iter()
            .find(|(owner, _)| owner == profile_id)
            .and_then(|(_, due)| *due);
        Ok(QuestBook {
            held: sorted_by(held, |quest: &HeldQuest| {
                (quest.arrived_at, quest.quest_id.clone())
            }),
            next_due_at,
        })
    }

    pub fn quests_change(f: &mut FakeTx<'_>, grant: &QuestGrant) -> Result<bool, StoreError> {
        let tables = call(f, "economy.quests.change")?;
        let held = tables
            .held_quests
            .iter()
            .position(|(owner, quest)| *owner == grant.profile_id && quest.quest_id == grant.quest_id);
        match (grant.change, held) {
            (QuestChange::Arrived, None) => tables.held_quests.push((
                grant.profile_id.clone(),
                HeldQuest {
                    quest_id: grant.quest_id.clone(),
                    progress: 0,
                    arrived_at: grant.at,
                },
            )),
            (QuestChange::Progressed, Some(at)) => {
                let quest = &mut tables.held_quests[at].1;
                match quest.progress.checked_add(grant.progress) {
                    Some(progress) if progress >= 0 => quest.progress = progress,
                    _ => return Ok(false),
                }
            }
            (QuestChange::Completed | QuestChange::Removed, Some(at)) => {
                tables.held_quests.remove(at);
            }
            _ => return Ok(false),
        }
        tables.quest_grants.push(grant.clone());
        Ok(true)
    }

    pub fn quests_set_next_due(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        next_due_at: Option<i64>,
    ) -> Result<(), StoreError> {
        let tables = call(f, "economy.quests.setNextDue")?;
        match tables
            .quest_schedules
            .iter_mut()
            .find(|(owner, _)| owner == profile_id)
        {
            Some((_, due)) => *due = next_due_at,
            None => tables.quest_schedules.push((profile_id.to_string(), next_due_at)),
        }
        Ok(())
    }

    pub fn quests_removed_count(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        from: i64,
        until: i64,
    ) -> Result<i64, StoreError> {
        let tables = call(f, "economy.quests.removedCount")?;
        let count = tables
            .quest_grants
            .iter()
            .filter(|grant| {
                grant.profile_id == profile_id
                    && grant.change == QuestChange::Removed
                    && grant.reason == EconomyReason::Quest
                    && (from..until).contains(&grant.at)
            })
            .count();
        Ok(i64::try_from(count).unwrap_or(i64::MAX))
    }

    pub fn cosmetics_get(f: &mut FakeTx<'_>, profile_id: &str) -> Result<OwnedCosmetics, StoreError> {
        let tables = call(f, "economy.cosmetics.get")?;
        let cards = tables
            .card_cosmetics
            .iter()
            .filter(|(owner, _, _)| owner == profile_id)
            .map(|(_, card_id, cosmetic_id)| CardCosmetic {
                card_id: card_id.clone(),
                cosmetic_id: cosmetic_id.clone(),
            })
            .collect();
        let account = tables
            .account_cosmetics
            .iter()
            .filter(|(owner, _)| owner == profile_id)
            .map(|(_, cosmetic_id)| cosmetic_id.clone())
            .collect();
        Ok(OwnedCosmetics {
            cards: sorted_by(cards, |owned: &CardCosmetic| {
                (owned.card_id.clone(), owned.cosmetic_id.clone())
            }),
            account: sorted_by(account, String::clone),
        })
    }

    pub fn cosmetics_grant(f: &mut FakeTx<'_>, grant: &CosmeticGrant) -> Result<bool, StoreError> {
        Ok(change_cosmetic(call(f, "economy.cosmetics.grant")?, grant))
    }

    /// None of them once one is owned already, so every pair is checked before any is written.
    pub fn cosmetics_grant_all(f: &mut FakeTx<'_>, grants: &[CosmeticGrant]) -> Result<bool, StoreError> {
        let tables = call(f, "economy.cosmetics.grantAll")?;
        if grants.iter().any(|grant| holds_cosmetic(tables, grant)) {
            return Ok(false);
        }
        for grant in grants {
            change_cosmetic(tables, grant);
        }
        Ok(true)
    }

    /// None of them unless every one is owned.
    pub fn cosmetics_clear_all(f: &mut FakeTx<'_>, grants: &[CosmeticGrant]) -> Result<bool, StoreError> {
        let tables = call(f, "economy.cosmetics.clearAll")?;
        if !grants.iter().all(|grant| holds_cosmetic(tables, grant)) {
            return Ok(false);
        }
        for grant in grants {
            change_cosmetic(tables, grant);
        }
        Ok(true)
    }

    /// The card set's key for the cosmetic `grant` names, on `card_id`.
    fn card_cosmetic_key(grant: &CosmeticGrant, card_id: &str) -> (String, String, String) {
        (
            grant.profile_id.clone(),
            card_id.to_string(),
            grant.cosmetic_id.clone(),
        )
    }

    /// Whether the account owns the cosmetic `grant` names, on its card or on the account.
    fn holds_cosmetic(tables: &EconomyTables, grant: &CosmeticGrant) -> bool {
        match grant.card_id.as_deref() {
            Some(card_id) => tables.card_cosmetics.contains(&card_cosmetic_key(grant, card_id)),
            None => tables
                .account_cosmetics
                .iter()
                .any(|(owner, cosmetic_id)| *owner == grant.profile_id && *cosmetic_id == grant.cosmetic_id),
        }
    }

    /// One grant, as `Tx::economy_cosmetics_grant` writes it.
    fn change_cosmetic(tables: &mut EconomyTables, grant: &CosmeticGrant) -> bool {
        let owns = grant.delta > 0;
        let changed = match grant.card_id.as_deref() {
            Some(card_id) => {
                let key = card_cosmetic_key(grant, card_id);
                if owns {
                    tables.card_cosmetics.insert(key)
                } else {
                    // Both readers sort, so the stored order is never seen: a swap is enough.
                    tables.card_cosmetics.swap_remove(&key)
                }
            }
            None => {
                let held = tables.account_cosmetics.iter().position(|(owner, cosmetic_id)| {
                    *owner == grant.profile_id && *cosmetic_id == grant.cosmetic_id
                });
                match (owns, held) {
                    (true, None) => {
                        tables
                            .account_cosmetics
                            .push((grant.profile_id.clone(), grant.cosmetic_id.clone()));
                        true
                    }
                    (false, Some(at)) => {
                        tables.account_cosmetics.remove(at);
                        true
                    }
                    _ => false,
                }
            }
        };
        if changed {
            tables.cosmetic_grants.push(grant.clone());
        }
        changed
    }

    pub fn card_picks_get(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Vec<CardPicks>, StoreError> {
        let tables = call(f, "economy.cardPicks.get")?;
        let rows = tables
            .card_picks
            .iter()
            .filter(|(owner, _)| owner == profile_id)
            .map(|(_, picks)| picks.clone())
            .collect();
        Ok(sorted_by(rows, |picks: &CardPicks| picks.card_id.clone()))
    }

    pub fn wardrobes_get(
        f: &mut FakeTx<'_>,
        profile_ids: &[String],
        card_ids: &[String],
    ) -> Result<Vec<Wardrobe>, StoreError> {
        call(f, "economy.wardrobes.get")?;
        profile_ids
            .iter()
            .map(|id| {
                let mut owned = cosmetics_get(f, id)?;
                owned.cards.retain(|held| card_ids.contains(&held.card_id));
                let mut cards = card_picks_get(f, id)?;
                cards.retain(|picks| card_ids.contains(&picks.card_id));
                Ok(Wardrobe {
                    owned,
                    settings: crate::db::fake::player_settings_get(f, id)?,
                    cards,
                })
            })
            .collect()
    }

    pub fn card_picks_put(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        picks: &CardPicks,
        _at: i64,
    ) -> Result<(), StoreError> {
        let tables = call(f, "economy.cardPicks.put")?;
        let held = tables
            .card_picks
            .iter()
            .position(|(owner, held)| owner == profile_id && held.card_id == picks.card_id);
        match (held, picks.is_empty()) {
            (Some(at), true) => {
                tables.card_picks.remove(at);
            }
            (Some(at), false) => tables.card_picks[at].1 = picks.clone(),
            (None, true) => {}
            (None, false) => tables.card_picks.push((profile_id.to_string(), picks.clone())),
        }
        Ok(())
    }

    pub fn card_picks_upload(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        picks: &[CardPicks],
        _at: i64,
    ) -> Result<u64, StoreError> {
        let tables = call(f, "economy.cardPicks.upload")?;
        let mut written = 0;
        for card in picks.iter().filter(|card| !card.is_empty()) {
            let held = tables
                .card_picks
                .iter()
                .any(|(owner, held)| owner == profile_id && held.card_id == card.card_id);
            if !held {
                tables.card_picks.push((profile_id.to_string(), card.clone()));
                written += 1;
            }
        }
        Ok(written)
    }

    pub fn cosmetic_owners(f: &mut FakeTx<'_>) -> Result<Vec<CosmeticOwners>, StoreError> {
        let people: Vec<String> = f
            .tables()
            .profiles
            .iter()
            .filter(|profile| profile.kind == ProfileKind::Human)
            .map(|profile| profile.id.clone())
            .collect();
        let tables = call(f, "economy.cosmeticOwners")?;
        let held = tables
            .card_cosmetics
            .iter()
            .map(|(owner, card_id, cosmetic_id)| (owner, Some(card_id.clone()), cosmetic_id.clone()))
            .chain(
                tables
                    .account_cosmetics
                    .iter()
                    .map(|(owner, cosmetic_id)| (owner, None, cosmetic_id.clone())),
            )
            .filter(|(owner, _, _)| people.contains(owner));
        let mut out: Vec<CosmeticOwners> = Vec::new();
        for (_, card_id, cosmetic_id) in held {
            match out
                .iter_mut()
                .find(|row| row.cosmetic_id == cosmetic_id && row.card_id == card_id)
            {
                Some(row) => row.owners += 1,
                None => {
                    let first_granted_at = tables
                        .cosmetic_grants
                        .iter()
                        .filter(|grant| {
                            grant.delta > 0
                                && grant.cosmetic_id == cosmetic_id
                                && grant.card_id == card_id
                                && people.contains(&grant.profile_id)
                        })
                        .map(|grant| grant.at)
                        .min();
                    out.push(CosmeticOwners {
                        cosmetic_id,
                        card_id,
                        owners: 1,
                        first_granted_at,
                    });
                }
            }
        }
        Ok(sorted_by(out, |row| {
            (row.cosmetic_id.clone(), row.card_id.clone())
        }))
    }

    /// The fake's transactions already run one at a time (`db::fake::FakeTx`), so its lock is only
    /// the seams.
    pub fn lock_account(f: &mut FakeTx<'_>, _profile_id: &str) -> Result<(), StoreError> {
        call(f, "economy.lock")?;
        Ok(())
    }

    pub fn lock_accounts(f: &mut FakeTx<'_>, _profile_ids: &[&str]) -> Result<(), StoreError> {
        call(f, "economy.lockMany")?;
        Ok(())
    }

    pub fn payout_reads(
        f: &mut FakeTx<'_>,
        profile_ids: &[&str],
        from: i64,
        until: i64,
    ) -> Result<Vec<(i64, Vec<SetTrack>)>, StoreError> {
        let tables = call(f, "economy.payouts.reads")?;
        Ok(profile_ids
            .iter()
            .map(|id| {
                (
                    game_jlore_of(tables, id, from, until, "").day,
                    tracks_of(tables, id),
                )
            })
            .collect())
    }

    pub fn payouts_write(f: &mut FakeTx<'_>, payouts: &Payouts) -> Result<(), StoreError> {
        let tables = call(f, "economy.payouts.write")?;
        for grant in &payouts.jlore {
            add_jlore(tables, grant);
        }
        for grant in &payouts.items {
            add_item(tables, grant);
        }
        for grant in &payouts.tracks {
            move_track(tables, grant)
                .ok_or_else(|| refused(format!("no {} track is left by {grant:?}", grant.set_id)))?;
        }
        Ok(())
    }

    pub fn ledger_get(f: &mut FakeTx<'_>, profile_id: &str) -> Result<EconomyLedger, StoreError> {
        let tables = call(f, "economy.ledger.get")?;
        fn mine<T: Clone>(rows: &[T], owner: impl Fn(&T) -> &str, profile_id: &str) -> Vec<T> {
            rows.iter()
                .filter(|row| owner(row) == profile_id)
                .cloned()
                .collect()
        }
        Ok(EconomyLedger {
            jlore: mine(&tables.jlore_grants, |row| &row.profile_id, profile_id),
            inventory: mine(&tables.inventory_grants, |row| &row.profile_id, profile_id),
            counters: mine(&tables.counter_grants, |row| &row.profile_id, profile_id),
            tracks: mine(&tables.track_grants, |row| &row.profile_id, profile_id),
            quests: mine(&tables.quest_grants, |row| &row.profile_id, profile_id),
            cosmetics: mine(&tables.cosmetic_grants, |row| &row.profile_id, profile_id),
            fleet: mine(&tables.fleet_grants, |row| &row.profile_id, profile_id),
        })
    }

    /// A seed already held is refused, as Postgres's primary key refuses it.
    pub fn practice_seed_insert(f: &mut FakeTx<'_>, seed: &PracticeSeed) -> Result<(), StoreError> {
        let tables = call(f, "economy.practiceSeeds.insert")?;
        if tables.practice_seeds.iter().any(|held| held.seed == seed.seed) {
            return Err(StoreError::Other(format!(
                "duplicate practice seed {}",
                seed.seed
            )));
        }
        tables.practice_seeds.push(seed.clone());
        Ok(())
    }

    pub fn practice_seed_get(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        seed: &str,
    ) -> Result<Option<PracticeSeed>, StoreError> {
        let tables = call(f, "economy.practiceSeeds.get")?;
        Ok(tables
            .practice_seeds
            .iter()
            .find(|held| held.seed == seed && held.profile_id == profile_id)
            .cloned())
    }

    pub fn practice_seed_claim(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        seed: &str,
        at: i64,
        claim: &PracticeClaim,
    ) -> Result<bool, StoreError> {
        let tables = call(f, "economy.practiceSeeds.claim")?;
        match tables
            .practice_seeds
            .iter_mut()
            .find(|held| held.seed == seed && held.profile_id == profile_id && held.claimed_at.is_none())
        {
            Some(held) => {
                held.claimed_at = Some(at);
                held.claim = Some(claim.clone());
                Ok(true)
            }
            None => Ok(false),
        }
    }

    pub fn practice_seed_settle(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        seed: &str,
        outcome: PracticeOutcome,
        at: i64,
    ) -> Result<bool, StoreError> {
        let tables = call(f, "economy.practiceSeeds.settle")?;
        match tables.practice_seeds.iter_mut().find(|held| {
            held.seed == seed
                && held.profile_id == profile_id
                && held.claimed_at.is_some()
                && held.settled.is_none()
        }) {
            Some(held) => {
                held.settled = Some(PracticeSettled {
                    outcome,
                    at,
                    answer: None,
                });
                held.claim = None;
                Ok(true)
            }
            None => Ok(false),
        }
    }

    pub fn practice_seed_answer(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        seed: &str,
        answer: &serde_json::Value,
    ) -> Result<bool, StoreError> {
        let tables = call(f, "economy.practiceSeeds.answer")?;
        let settled = tables
            .practice_seeds
            .iter_mut()
            .find(|held| held.seed == seed && held.profile_id == profile_id)
            .and_then(|held| held.settled.as_mut())
            .filter(|settled| settled.answer.is_none());
        Ok(settled
            .map(|settled| settled.answer = Some(answer.clone()))
            .is_some())
    }

    pub fn practice_seeds_unsettled(
        f: &mut FakeTx<'_>,
        claimed_before: i64,
    ) -> Result<Vec<PracticeSeed>, StoreError> {
        let tables = call(f, "economy.practiceSeeds.unsettled")?;
        let unsettled: Vec<PracticeSeed> = tables
            .practice_seeds
            .iter()
            .filter(|held| {
                held.claim.is_some()
                    && held.settled.is_none()
                    && held
                        .claimed_at
                        .is_some_and(|claimed_at| claimed_at < claimed_before)
            })
            .cloned()
            .collect();
        Ok(sorted_by(unsettled, |held| (held.claimed_at, held.seed.clone())))
    }

    pub fn practice_seed_release(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        seed: &str,
    ) -> Result<bool, StoreError> {
        let tables = call(f, "economy.practiceSeeds.release")?;
        let before = tables.practice_seeds.len();
        tables.practice_seeds.retain(|held| {
            !(held.seed == seed && held.profile_id == profile_id && held.claimed_at.is_none())
        });
        Ok(tables.practice_seeds.len() < before)
    }

    pub fn practice_seeds_open(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        issued_since: i64,
    ) -> Result<i64, StoreError> {
        let tables = call(f, "economy.practiceSeeds.open")?;
        let open = tables
            .practice_seeds
            .iter()
            .filter(|held| {
                held.profile_id == profile_id
                    && held.issued_at >= issued_since
                    && (held.claimed_at.is_none() || (held.claim.is_some() && held.settled.is_none()))
            })
            .count();
        Ok(i64::try_from(open).unwrap_or(i64::MAX))
    }

    pub fn practice_seeds_prune(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        issued_before: i64,
    ) -> Result<(), StoreError> {
        let tables = call(f, "economy.practiceSeeds.prune")?;
        tables.practice_seeds.retain(|held| {
            held.profile_id != profile_id
                || held.issued_at >= issued_before
                || (held.claim.is_some() && held.settled.is_none())
        });
        Ok(())
    }

    pub fn practice_seeds_purge(f: &mut FakeTx<'_>, issued_before: i64) -> Result<u64, StoreError> {
        let tables = call(f, "economy.practiceSeeds.purge")?;
        let before = tables.practice_seeds.len();
        tables.practice_seeds.retain(|held| {
            held.issued_at >= issued_before || (held.claim.is_some() && held.settled.is_none())
        });
        Ok(u64::try_from(before - tables.practice_seeds.len()).unwrap_or(u64::MAX))
    }

    pub fn practice_claim_count(f: &mut FakeTx<'_>, bucket: ClaimBucket, at: i64) -> Result<(), StoreError> {
        let tables = call(f, "economy.practiceClaimCounts.count")?;
        let (day, outcome) = (day_of(at), bucket.name());
        match tables
            .practice_claim_counts
            .iter_mut()
            .find(|row| row.day == day && row.outcome == outcome)
        {
            Some(row) => row.count += 1,
            None => tables.practice_claim_counts.push(PracticeClaimCount {
                day,
                outcome: outcome.to_string(),
                count: 1,
            }),
        }
        Ok(())
    }

    pub fn practice_claim_counts(f: &mut FakeTx<'_>) -> Result<Vec<PracticeClaimCount>, StoreError> {
        let tables = call(f, "economy.practiceClaimCounts.list")?;
        Ok(sorted_by(tables.practice_claim_counts.clone(), |row| {
            (row.day.clone(), row.outcome.clone())
        }))
    }

    pub fn idempotency_get(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        key: &str,
    ) -> Result<Option<IdempotencyRow>, StoreError> {
        let tables = call(f, "economy.idempotencyKeys.get")?;
        Ok(tables
            .idempotency_keys
            .iter()
            .find(|held| held.profile_id == profile_id && held.key == key)
            .cloned())
    }

    /// A key the profile already holds is refused, as Postgres's primary key refuses it.
    pub fn idempotency_put(f: &mut FakeTx<'_>, row: &IdempotencyRow) -> Result<(), StoreError> {
        let tables = call(f, "economy.idempotencyKeys.put")?;
        if tables
            .idempotency_keys
            .iter()
            .any(|held| held.profile_id == row.profile_id && held.key == row.key)
        {
            return Err(StoreError::Other(format!(
                "duplicate idempotency key {} for {}",
                row.key, row.profile_id
            )));
        }
        tables.idempotency_keys.push(row.clone());
        Ok(())
    }

    pub fn idempotency_sweep(f: &mut FakeTx<'_>, created_before: i64) -> Result<u64, StoreError> {
        let tables = call(f, "economy.idempotencyKeys.sweep")?;
        let before = tables.idempotency_keys.len();
        tables
            .idempotency_keys
            .retain(|held| held.created_at >= created_before);
        Ok(u64::try_from(before - tables.idempotency_keys.len()).unwrap_or(u64::MAX))
    }

    pub fn news_claims_get(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Vec<String>, StoreError> {
        let tables = call(f, "economy.newsClaims.get")?;
        let ids: Vec<String> = tables
            .news_claims
            .iter()
            .filter(|held| held.profile_id == profile_id)
            .map(|held| held.news_id.clone())
            .collect();
        Ok(sorted_by(ids, |id| id.clone()))
    }

    /// A claim the profile already holds writes nothing, as Postgres's `on conflict do nothing` does.
    pub fn news_claim(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        news_id: &str,
        at: i64,
    ) -> Result<bool, StoreError> {
        let tables = call(f, "economy.newsClaims.put")?;
        if tables
            .news_claims
            .iter()
            .any(|held| held.profile_id == profile_id && held.news_id == news_id)
        {
            return Ok(false);
        }
        tables.news_claims.push(NewsClaim {
            profile_id: profile_id.to_string(),
            news_id: news_id.to_string(),
            claimed_at: at,
        });
        Ok(true)
    }

    /// One call for the lot; each id the profile holds already writes nothing.
    pub fn news_claim_all(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        news_ids: &[String],
        at: i64,
    ) -> Result<Vec<String>, StoreError> {
        let tables = call(f, "economy.newsClaims.putAll")?;
        let mut written = Vec::new();
        for news_id in news_ids {
            if tables
                .news_claims
                .iter()
                .any(|held| held.profile_id == profile_id && held.news_id == *news_id)
            {
                continue;
            }
            tables.news_claims.push(NewsClaim {
                profile_id: profile_id.to_string(),
                news_id: news_id.clone(),
                claimed_at: at,
            });
            written.push(news_id.clone());
        }
        Ok(written)
    }

    pub fn card_proficiency_get(
        f: &mut FakeTx<'_>,
        profile_id: &str,
    ) -> Result<Vec<CardProficiency>, StoreError> {
        let tables = call(f, "economy.cardProficiency.get")?;
        let rows = tables
            .card_proficiency
            .iter()
            .filter(|(owner, _)| owner == profile_id)
            .map(|(_, row)| row.clone())
            .collect();
        Ok(sorted_by(rows, |row: &CardProficiency| row.card_id.clone()))
    }

    /// Every row or none, as Postgres's one statement: a level below a held stamp refuses the lot,
    /// as migration 0081's stamp check does.
    pub fn card_proficiency_put(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        rows: &[CardProficiency],
        _at: i64,
    ) -> Result<(), StoreError> {
        let tables = call(f, "economy.cardProficiency.put")?;
        let held = |tables: &EconomyTables, card_id: &str| {
            tables
                .card_proficiency
                .iter()
                .position(|(owner, held)| owner == profile_id && held.card_id == card_id)
        };
        for row in rows {
            let stamp = held(tables, &row.card_id).and_then(|at| tables.card_proficiency[at].1.stamp);
            if stamp.is_some_and(|stamp| stamp > row.level) {
                return Err(super::refused(format!(
                    "{}'s level {} is below the stamp it wears",
                    row.card_id, row.level
                )));
            }
        }
        for row in rows {
            match held(tables, &row.card_id) {
                Some(at) => {
                    let held = &mut tables.card_proficiency[at].1;
                    held.plays = row.plays;
                    held.level = row.level;
                }
                None => tables.card_proficiency.push((
                    profile_id.to_string(),
                    CardProficiency {
                        stamp: None,
                        ..row.clone()
                    },
                )),
            }
        }
        Ok(())
    }

    pub fn card_proficiency_stamp(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        card_id: &str,
        stamp: Option<i64>,
        _at: i64,
    ) -> Result<bool, StoreError> {
        let tables = call(f, "economy.cardProficiency.stamp")?;
        let Some((_, held)) = tables
            .card_proficiency
            .iter_mut()
            .find(|(owner, held)| owner == profile_id && held.card_id == card_id)
        else {
            return Ok(false);
        };
        if stamp.is_some_and(|stamp| stamp > held.level) {
            return Ok(false);
        }
        held.stamp = stamp;
        Ok(true)
    }
}
