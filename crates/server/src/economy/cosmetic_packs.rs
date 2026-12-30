//! Cosmetic packs and the Chase Shard bar (SPEC §14.2, §14.6): opening the pack the cosmetic token
//! cycle's last step pays, the bar each opening fills and the chase it buys.
//!
//! - The roll and the decision around it are `jackioh_shared::economy`'s
//!   (`cosmetic_pack::roll_cosmetic_pack`, `open::open_cosmetic_pack`): the pure roll from the shipped
//!   sets' pool, the holdings and a seed to what each slot grants (R1306000, R1306001), and every write
//!   an opening makes. This module reads the records, calls the decision and writes its grants.
//! - [`buy_cosmetic_packs_once`] (R10042000) sells packs for Jlore, as `packs::buy_pack_once` sells card packs.
//! - [`open_cosmetic_pack_once`], [`buy_cosmetic_packs_once`] and [`buy_chase_once`] each take an optional `Idempotency-Key`, under
//!   which a retry answers as its first try did and spends nothing again (R2124000).
//! - The routes, all `AuthLevel::Active`, each spend in the account's turn (`economy::spend_slots`,
//!   R2378000).
//!
//! An opening and a purchase run under the account's lock (R1301003), so neither rolls on, nor spends,
//! counters the other is moving.

use std::sync::Arc;

use jackioh_shared::economy::bars::{BarState, BarsSettled};
use jackioh_shared::economy::cosmetic_pack::{
    CosmeticHoldings, CosmeticSlot, CosmeticSlotGrant, KindOdds, kind_odds,
};
use jackioh_shared::economy::ledger::{Counter, InventoryItem, LedgerGrant};
use jackioh_shared::economy::open::{
    CosmeticPackInputs, PackRecords, RefusalReason, open_cosmetic_pack as decide,
};
use jackioh_shared::economy::roll::{PackKind, pack_pool};
use jackioh_shared::economy::tiers::{TierOdds, cosmetic_odds};
use serde::{Deserialize, Serialize};

use crate::api::collection::{caller_profile, owned_in};
use crate::api::crypto::SystemIds;
use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, bad_request, ok_of, optional_str, str};
use crate::app::App;
use crate::config::{
    CHASE_SHARD_PACKS, COSMETIC_PACK_FLOOR_RARITY, COSMETIC_PACK_PRICE_JLORE, LEVEL_SKIP_WEIGHT,
    TIER_WEIGHT_TOTAL,
};
use crate::cosmetics::Cosmetic;
use crate::db::store::Tx;
use crate::economy::grants::{Writing, counters_of, grant_counter, internal_refusal, write_grants};
use crate::economy::idempotency::{RequestKey, Spent, keep, replayed};
use crate::economy::packs::buy_count_of;
use crate::economy::store::{CosmeticGrant, EconomyReason, InventoryGrant, JloreGrant, JloreReason};
use crate::economy::tokens::{choice_of, conflict, held, next_level_only, unsold};

/// What opening a cosmetic pack answers.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OpenedCosmeticPack {
    pub slots: Vec<CosmeticSlot>,
    /// The Chase Shard bar's points the opening found, read in its transaction, so a client fills
    /// the bar from here to `shard_bar` as it does the token bars (`bars`).
    pub shard_before: i64,
    pub shard_bar: BarState,
    pub unopened: i64,
    pub bars: BarsSettled,
}

/// A cosmetic pack's odds as `GET /api/cosmetic-packs` shows them (R1339000): one roll of a slot and of
/// the floored slot on `COSMETIC_TIER_WEIGHTS`, the fallback included. R3015003: `level_skip`, the
/// chance a slot that finds a level past the next one open grants it and every level below it. R10042000:
/// `kinds` and `floored_kinds`, the same two slots' chance of a hero, an emote, a picture and a frame, for what
/// the caller owns now.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CosmeticPackOdds {
    pub slot: TierOdds,
    pub floored_slot: TierOdds,
    pub level_skip: f64,
    pub kinds: KindOdds,
    pub floored_kinds: KindOdds,
}

/// R3015003: the chance an out-of-order pull is taken where one is open, as both odds `GET`s list it.
pub fn level_skip_chance() -> f64 {
    f64::from(LEVEL_SKIP_WEIGHT) / f64::from(TIER_WEIGHT_TOTAL)
}

/// What buying cosmetic packs answers (R10042000).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BoughtCosmeticPacks {
    pub jlore: i64,
    pub unopened: i64,
}

/// What `GET /api/cosmetic-packs` reads back (R1306002, R1339000), with a pack's price (R10042000).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CosmeticPacks {
    pub price: i32,
    pub shard_bar: BarState,
    pub unopened: i64,
    pub odds: CosmeticPackOdds,
}

fn no_pack_held() -> ApiError {
    ApiError::new(ApiErrorCode::Conflict, "no unopened cosmetic pack")
}

/// R10042000: buys `count` cosmetic packs for `count` × `COSMETIC_PACK_PRICE_JLORE` in one transaction under the
/// account's lock: one Jlore row of the total and one inventory row per pack, reason `pack_purchase`. A wallet
/// that cannot cover the whole spend is 409, writing nothing. Under an `Idempotency-Key` (R2124000) as an opening.
pub async fn buy_cosmetic_packs_once(
    app: &App,
    profile_id: &str,
    count: usize,
    request: Option<&RequestKey>,
) -> Result<Spent<BoughtCosmeticPacks>, ApiError> {
    let mut tx = app.db.begin(Some(profile_id)).await?;
    tx.economy_lock_account(profile_id).await?;
    if let Some(before) = replayed(&mut tx, profile_id, request).await? {
        return Ok(before);
    }
    let at = crate::app::now_ms();
    let reference = Some("cosmetic".to_string());
    let total = i64::from(COSMETIC_PACK_PRICE_JLORE)
        * i64::try_from(count).map_err(|_| ApiError::internal("a pack count past an i64"))?;
    let jlore = tx
        .economy_jlore_grant(&JloreGrant {
            profile_id: profile_id.to_string(),
            delta: -total,
            reason: JloreReason::PackPurchase,
            reference: reference.clone(),
            dev: false,
            at,
        })
        .await?
        .ok_or_else(|| conflict("not enough Jlore for a cosmetic pack"))?;
    let grant = InventoryGrant {
        profile_id: profile_id.to_string(),
        item: InventoryItem::CosmeticPack,
        key: String::new(),
        delta: 1,
        reason: EconomyReason::PackPurchase,
        reference,
        dev: false,
        at,
    };
    tx.economy_inventory_grant_all(&vec![grant; count]).await?;
    let bought = BoughtCosmeticPacks {
        jlore,
        unopened: held(
            &tx.economy_inventory_get(profile_id).await?,
            InventoryItem::CosmeticPack,
            "",
        ),
    };
    keep(&mut tx, profile_id, request, &bought).await?;
    tx.commit().await?;
    tracing::info!(event = "cosmetic_packs.bought", "profileId" = %profile_id, count);
    Ok(Spent::Now(bought))
}

/// §14.6: opens one unopened cosmetic pack in one transaction. Under the account's lock (R1301003) it
/// rolls the opening from `seed` (`jackioh_shared`'s `open_cosmetic_pack` over the shipped sets' pool)
/// and writes every grant: the pack spent, the new cards (collection and ledger, reason `pack`), the
/// cosmetics, the Chase Shard bar's one, and both token bars' points, each full bar paying its tokens
/// with the overflow kept (R1305000, R1306001). Economy rows' `ref` is the opening's log; the
/// collection's rows have none and share its `at`. No pack held is 409, writing nothing. Under an
/// `Idempotency-Key` (R2124000) as `packs::open_pack_once`.
pub async fn open_cosmetic_pack_once(
    app: &App,
    profile_id: &str,
    registry: &[Cosmetic],
    seed: &str,
    request: Option<&RequestKey>,
) -> Result<Spent<OpenedCosmeticPack>, ApiError> {
    let mut tx = app.db.begin(Some(profile_id)).await?;
    tx.economy_lock_account(profile_id).await?;
    if let Some(before) = replayed(&mut tx, profile_id, request).await? {
        return Ok(before);
    }
    let packs = held(
        &tx.economy_inventory_get(profile_id).await?,
        InventoryItem::CosmeticPack,
        "",
    );
    let records = PackRecords {
        held: packs,
        owned: owned_in(&mut tx, profile_id).await?,
        cosmetics: tx.economy_cosmetics_get(profile_id).await?,
        counters: counters_of(&tx.economy_counters_get(profile_id).await?),
    };
    let inputs = CosmeticPackInputs {
        pool: pack_pool(&app.catalog.defs, PackKind::Global),
        registry: registry.to_vec(),
        catalog: app.catalog.version.clone(),
    };
    let at = crate::app::now_ms();
    let opening = decide(&records, &inputs, seed, at).map_err(|refusal| match refusal.reason {
        RefusalReason::NoPackHeld => no_pack_held(),
        _ => ApiError::internal(refusal.message),
    })?;
    let reference = Some(serde_json::to_string(&opening.log)?);

    let unopened = write_grants(
        &mut tx,
        &Writing {
            profile_id,
            reference: &reference,
            dev: false,
            at: opening.at,
        },
        &opening.grants,
        |grant| match grant {
            LedgerGrant::Inventory { delta, .. } if *delta < 0 => no_pack_held(),
            other => internal_refusal(other),
        },
    )
    .await?
    .ok_or_else(|| ApiError::internal("an opening spends its pack first"))?;

    let spent = opening
        .slots
        .iter()
        .filter(|slot| slot.grant == CosmeticSlotGrant::Bars)
        .count();
    let cards = opening
        .grants
        .iter()
        .find_map(|grant| match grant {
            LedgerGrant::Cards { cards } => Some(cards.len()),
            _ => None,
        })
        .unwrap_or(0);
    let opened = OpenedCosmeticPack {
        slots: opening.slots,
        shard_before: opening.shard_before,
        shard_bar: opening.shard_bar,
        unopened,
        bars: opening.bars,
    };
    keep(&mut tx, profile_id, request, &opened).await?;

    tx.commit().await?;
    tracing::info!(
        event = "cosmetic_packs.opened",
        "profileId" = %profile_id,
        cards,
        spent,
    );
    Ok(Spent::Now(opened))
}

/// §14.6: a full Chase Shard bar buys any chase cosmetic (Legendary or Mythic, R1333000) the account
/// does not own, per-card for a card it owns (a full art names its own card alone, R1313000) or on the
/// account, in one transaction: the cosmetic's grant, then the bar emptied (R1306002). An unknown
/// cosmetic id is 400. Refuses with 409, writing nothing, when the bar is not full, the cosmetic sits
/// below Legendary, a per-card cosmetic names no owned card, an account cosmetic is given one, or it is
/// already owned (a ledger row, or a default or starter, which §14.2 gives every account), in that
/// order. Answers the bar and packs after it, read in its transaction. Under an `Idempotency-Key`
/// (R2124000) as an opening, the key read before the bar (a retry finds the bar its first try emptied).
pub async fn buy_chase_once(
    app: &App,
    profile_id: &str,
    registry: &[Cosmetic],
    cosmetic_id: &str,
    card_id: Option<&str>,
    request: Option<&RequestKey>,
) -> Result<Spent<CosmeticPacks>, ApiError> {
    let cosmetic = registry
        .iter()
        .find(|entry| entry.id == cosmetic_id)
        .ok_or_else(|| bad_request(format!("no cosmetic is named \"{cosmetic_id}\"")))?;
    if let Some(why) = unsold(cosmetic, card_id) {
        return Err(bad_request(why));
    }
    let mut tx = app.db.begin(Some(profile_id)).await?;
    tx.economy_lock_account(profile_id).await?;
    if let Some(before) = replayed(&mut tx, profile_id, request).await? {
        return Ok(before);
    }
    let bar = counters_of(&tx.economy_counters_get(profile_id).await?).chase_shard;
    let owned = owned_in(&mut tx, profile_id).await?;
    let cosmetics = tx.economy_cosmetics_get(profile_id).await?;
    let choice = choice_of(cosmetic, card_id, &owned, &cosmetics);
    next_level_only(registry, cosmetic, card_id, &cosmetics)?;
    if bar < CHASE_SHARD_PACKS {
        return Err(conflict("the Chase Shard bar isn't full"));
    }
    // The registry's chase mark, a Legendary or Mythic cosmetic's but a Jlorious one's, which only
    // reaching Jlorious grants (R2755000).
    if !cosmetic.chase {
        return Err(conflict(
            "the Chase Shard bar buys only a chase: a Legendary or Mythic cosmetic, but the Jlorious one",
        ));
    }
    if !choice.fits {
        return Err(conflict("that cosmetic fits no card held for it"));
    }
    if choice.owned {
        return Err(conflict("that cosmetic is already owned"));
    }
    let at = crate::app::now_ms();
    let granted = tx
        .economy_cosmetics_grant(&CosmeticGrant {
            profile_id: profile_id.to_string(),
            card_id: card_id.map(str::to_string),
            cosmetic_id: cosmetic_id.to_string(),
            delta: 1,
            reason: EconomyReason::ChaseShard,
            reference: None,
            dev: false,
            at,
        })
        .await?;
    if !granted {
        return Err(conflict("that cosmetic is already owned"));
    }
    grant_counter(
        &mut tx,
        profile_id,
        Counter::ChaseShardBar,
        -bar,
        EconomyReason::ChaseShard,
        at,
    )
    .await?;
    let packs = cosmetic_packs_in(app, &mut tx, profile_id, registry).await?;
    keep(&mut tx, profile_id, request, &packs).await?;
    tx.commit().await?;
    tracing::info!(event = "cosmetic_packs.chase_bought", "profileId" = %profile_id, cosmetic = cosmetic_id);
    Ok(Spent::Now(packs))
}

async fn read_cosmetic_packs(
    app: &App,
    profile_id: &str,
    registry: &[Cosmetic],
) -> Result<CosmeticPacks, ApiError> {
    let mut tx = app.db.begin(Some(profile_id)).await?;
    let packs = cosmetic_packs_in(app, &mut tx, profile_id, registry).await?;
    tx.commit().await?;
    Ok(packs)
}

/// [`CosmeticPacks`] as `tx` reads them; a chase's purchase reads its answer through it before its
/// commit.
async fn cosmetic_packs_in(
    app: &App,
    tx: &mut Tx<'_>,
    profile_id: &str,
    registry: &[Cosmetic],
) -> Result<CosmeticPacks, ApiError> {
    let counters = counters_of(&tx.economy_counters_get(profile_id).await?);
    let inventory = tx.economy_inventory_get(profile_id).await?;
    let holdings = CosmeticHoldings::of(
        owned_in(tx, profile_id).await?,
        &tx.economy_cosmetics_get(profile_id).await?,
    );
    let (kinds, floored_kinds) = kind_odds(
        &pack_pool(&app.catalog.defs, PackKind::Global),
        &holdings,
        registry,
    );
    Ok(CosmeticPacks {
        price: COSMETIC_PACK_PRICE_JLORE,
        shard_bar: BarState {
            points: counters.chase_shard,
            size: CHASE_SHARD_PACKS,
        },
        unopened: held(&inventory, InventoryItem::CosmeticPack, ""),
        odds: CosmeticPackOdds {
            slot: cosmetic_odds(None),
            floored_slot: cosmetic_odds(Some(COSMETIC_PACK_FLOOR_RARITY)),
            level_skip: level_skip_chance(),
            kinds,
            floored_kinds,
        },
    })
}

/// `GET /api/cosmetic-packs` (`AuthLevel::Active`): [`read_cosmetic_packs`].
pub async fn get_cosmetic_packs(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let registry = shipped_registry()?;
    ok_of(&read_cosmetic_packs(app, &profile.id, &registry).await?)
}

/// The shipped registry, whose failure to read is the server's fault.
pub(crate) fn shipped_registry() -> Result<Vec<Cosmetic>, ApiError> {
    crate::cosmetics::shipped().map_err(|error| ApiError::internal(format!("cosmetics.json: {error}")))
}

/// `POST /api/cosmetic-packs/buy` (`AuthLevel::Active`): `{ count? }`, 1 to `PACKS_BUY_MAX` packs and one when left
/// out (R10042000), with an optional `Idempotency-Key` (R2124000); [`buy_cosmetic_packs_once`] in the account's
/// spend turn (R2378000).
pub async fn post_buy(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let count = buy_count_of(&req.body)?;
    let request = RequestKey::of(app, &req, "/api/cosmetic-packs/buy")?;
    let _turn = app.spends.claim(&profile.id).await?;
    buy_cosmetic_packs_once(app, &profile.id, count, request.as_ref())
        .await?
        .answer()
}

/// `POST /api/cosmetic-packs/open` (`AuthLevel::Active`), with an optional `Idempotency-Key`
/// (R2124000): [`open_cosmetic_pack_once`] over the shipped registry in the account's spend turn
/// (R2378000), from a fresh seed (`SystemIds::seed`, 16 random bytes), so no seed the account can read
/// foretells a later roll (§14.11).
pub async fn post_open(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let request = RequestKey::of(app, &req, "/api/cosmetic-packs/open")?;
    let registry = shipped_registry()?;
    let _turn = app.spends.claim(&profile.id).await?;
    open_cosmetic_pack_once(app, &profile.id, &registry, &SystemIds.seed(), request.as_ref())
        .await?
        .answer()
}

/// `POST /api/cosmetic-packs/chase` (`AuthLevel::Active`): `{ cosmeticId, cardId? }` over the shipped
/// registry, with an optional `Idempotency-Key` (R2124000); [`buy_chase_once`] in the account's spend
/// turn (R2378000).
pub async fn post_chase(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let cosmetic_id = str(&req.body, "cosmeticId")?;
    let card_id = optional_str(&req.body, "cardId")?;
    let request = RequestKey::of(app, &req, "/api/cosmetic-packs/chase")?;
    let registry = shipped_registry()?;
    let _turn = app.spends.claim(&profile.id).await?;
    buy_chase_once(
        app,
        &profile.id,
        &registry,
        &cosmetic_id,
        card_id.as_deref(),
        request.as_ref(),
    )
    .await?
    .answer()
}
