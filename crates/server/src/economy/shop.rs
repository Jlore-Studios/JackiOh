//! Cosmetics the Shop sells by name for Jlore (SPEC §14.6; #10042): the featured section (R10042001) and the hero
//! bundles (R10042002). What is for sale, for how much and to whom is `jackioh_shared::economy::shop`'s, pure over
//! the registry, the clock and what the account owns; this module reads the records and writes the purchase.
//!
//! Both purchases are spends (R2378000, R2124000) and always take the account's lock, key or none, so of two tabs
//! buying one cosmetic the second finds it owned. A key is looked up before anything is judged: a retry after the
//! section changed, or after its first try landed, answers as that try did.

use std::collections::BTreeSet;
use std::sync::Arc;

use jackioh_shared::economy::shop::{BUNDLES, BundleQuote, ForSale, featured_at, price_of, quote};
use serde::{Deserialize, Serialize};

use crate::api::collection::caller_profile;
use crate::api::http::{ApiError, ApiResult, Req, bad_request, ok_of, str};
use crate::app::App;
use crate::config::{BUNDLE_PRICE_PERCENT, COSMETIC_PRICES_JLORE, CosmeticPrices, FEATURED_PERIOD_DAYS};
use crate::cosmetics::Cosmetic;
use crate::db::store::Tx;
use crate::economy::cosmetic_packs::shipped_registry;
use crate::economy::idempotency::{RequestKey, Spent, keep, replayed};
use crate::economy::store::{CosmeticGrant, EconomyReason, JloreGrant, JloreReason};
use crate::economy::tokens::conflict;

/// One featured cosmetic for the caller.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FeaturedItem {
    #[serde(flatten)]
    pub item: ForSale,
    pub owned: bool,
}

/// What `GET /api/shop` answers.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ShopView {
    pub jlore: i64,
    pub featured: Vec<FeaturedItem>,
    /// How long the featured items still stand: a length of time, so a wrong device clock counts it down right.
    pub ends_in_ms: i64,
    pub bundles: Vec<BundleQuote>,
    /// What `/purchases` says of the prices: a cosmetic by name, a bundle's share of it and the period.
    pub prices: CosmeticPrices,
    pub bundle_percent: i64,
    pub period_days: i64,
}

/// What both purchases answer: the balance after it and the cosmetics it granted.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BoughtCosmetics {
    pub jlore: i64,
    pub granted: Vec<String>,
}

async fn account_cosmetics(tx: &mut Tx<'_>, profile_id: &str) -> Result<BTreeSet<String>, ApiError> {
    Ok(tx
        .economy_cosmetics_get(profile_id)
        .await?
        .account
        .into_iter()
        .collect())
}

/// Debits `price` and grants each of `cosmetics` to the account in the caller's transaction, every row's `ref`
/// `reference`. A wallet that cannot cover it, or a cosmetic already owned, is 409; the caller's transaction is
/// then dropped, so nothing is written.
async fn buy(
    tx: &mut Tx<'_>,
    profile_id: &str,
    price: i64,
    cosmetics: Vec<String>,
    reference: &str,
) -> Result<BoughtCosmetics, ApiError> {
    let at = crate::app::now_ms();
    let jlore = tx
        .economy_jlore_grant(&JloreGrant {
            profile_id: profile_id.to_string(),
            delta: -price,
            reason: JloreReason::Shop,
            reference: Some(reference.to_string()),
            dev: false,
            at,
        })
        .await?
        .ok_or_else(|| conflict("not enough Jlore for this"))?;
    for cosmetic_id in &cosmetics {
        let granted = tx
            .economy_cosmetics_grant(&CosmeticGrant {
                profile_id: profile_id.to_string(),
                card_id: None,
                cosmetic_id: cosmetic_id.clone(),
                delta: 1,
                reason: EconomyReason::Shop,
                reference: Some(reference.to_string()),
                dev: false,
                at,
            })
            .await?;
        if !granted {
            return Err(conflict("that cosmetic is already owned"));
        }
    }
    Ok(BoughtCosmetics {
        jlore,
        granted: cosmetics,
    })
}

/// R10042001: buys `cosmetic_id` at its price while it is featured. One no registry entry names, or that is never
/// sold, is 400. Then 409, writing nothing, in this order: no longer featured, already owned, too little Jlore.
pub async fn buy_featured_once(
    app: &App,
    profile_id: &str,
    registry: &[Cosmetic],
    cosmetic_id: &str,
    request: Option<&RequestKey>,
) -> Result<Spent<BoughtCosmetics>, ApiError> {
    if !registry
        .iter()
        .any(|cosmetic| cosmetic.id == cosmetic_id && price_of(cosmetic).is_some())
    {
        return Err(bad_request(format!(
            "no cosmetic for sale is named \"{cosmetic_id}\""
        )));
    }
    let mut tx = app.db.begin(Some(profile_id)).await?;
    tx.economy_lock_account(profile_id).await?;
    if let Some(before) = replayed(&mut tx, profile_id, request).await? {
        return Ok(before);
    }
    let item = featured_at(registry, crate::app::now_ms())
        .items
        .into_iter()
        .find(|item| item.cosmetic_id == cosmetic_id)
        .ok_or_else(|| conflict("that cosmetic is no longer featured"))?;
    if account_cosmetics(&mut tx, profile_id)
        .await?
        .contains(cosmetic_id)
    {
        return Err(conflict("that cosmetic is already owned"));
    }
    let bought = buy(
        &mut tx,
        profile_id,
        item.price,
        vec![item.cosmetic_id],
        cosmetic_id,
    )
    .await?;
    keep(&mut tx, profile_id, request, &bought).await?;
    tx.commit().await?;
    tracing::info!(event = "shop.featured_bought", "profileId" = %profile_id, cosmetic = cosmetic_id);
    Ok(Spent::Now(bought))
}

/// R10042002: buys the pieces of `bundle_id` the account lacks, for their prices in the bundle. An unknown bundle
/// is 400; one owned in full, then too little Jlore, 409, writing nothing.
pub async fn buy_bundle_once(
    app: &App,
    profile_id: &str,
    registry: &[Cosmetic],
    bundle_id: &str,
    request: Option<&RequestKey>,
) -> Result<Spent<BoughtCosmetics>, ApiError> {
    let unknown = || bad_request(format!("no bundle for sale is named \"{bundle_id}\""));
    let bundle = BUNDLES
        .iter()
        .find(|bundle| bundle.id == bundle_id)
        .ok_or_else(unknown)?;
    let mut tx = app.db.begin(Some(profile_id)).await?;
    tx.economy_lock_account(profile_id).await?;
    if let Some(before) = replayed(&mut tx, profile_id, request).await? {
        return Ok(before);
    }
    let owned = account_cosmetics(&mut tx, profile_id).await?;
    let quoted = quote(registry, bundle, &owned).ok_or_else(unknown)?;
    let missing: Vec<String> = quoted.missing().map(|piece| piece.cosmetic_id.clone()).collect();
    if missing.is_empty() {
        return Err(conflict("everything in that bundle is already owned"));
    }
    let bought = buy(&mut tx, profile_id, quoted.price, missing, bundle_id).await?;
    keep(&mut tx, profile_id, request, &bought).await?;
    tx.commit().await?;
    tracing::info!(event = "shop.bundle_bought", "profileId" = %profile_id, bundle = bundle_id);
    Ok(Spent::Now(bought))
}

/// `GET /api/shop` (`AuthLevel::Active`): the featured items and the bundles as the caller stands, and the prices.
pub async fn get_shop(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let registry = shipped_registry()?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let jlore = tx.economy_jlore_get(&profile.id).await?;
    let owned = account_cosmetics(&mut tx, &profile.id).await?;
    tx.commit().await?;
    let featured = featured_at(&registry, crate::app::now_ms());
    ok_of(&ShopView {
        jlore,
        ends_in_ms: featured.ends_in_ms,
        featured: featured
            .items
            .into_iter()
            .map(|item| FeaturedItem {
                owned: owned.contains(&item.cosmetic_id),
                item,
            })
            .collect(),
        bundles: BUNDLES
            .iter()
            .filter_map(|bundle| quote(&registry, bundle, &owned))
            .collect(),
        prices: COSMETIC_PRICES_JLORE,
        bundle_percent: BUNDLE_PRICE_PERCENT,
        period_days: FEATURED_PERIOD_DAYS,
    })
}

/// `POST /api/shop/featured` (`AuthLevel::Active`): `{ cosmeticId }`, with an optional `Idempotency-Key`
/// (R2124000); [`buy_featured_once`] in the account's spend turn (R2378000).
pub async fn post_featured(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let cosmetic_id = str(&req.body, "cosmeticId")?;
    let request = RequestKey::of(app, &req, "/api/shop/featured")?;
    let registry = shipped_registry()?;
    let _turn = app.spends.claim(&profile.id).await?;
    buy_featured_once(app, &profile.id, &registry, &cosmetic_id, request.as_ref())
        .await?
        .answer()
}

/// `POST /api/shop/bundle` (`AuthLevel::Active`): `{ bundleId }`, with an optional `Idempotency-Key` (R2124000);
/// [`buy_bundle_once`] in the account's spend turn (R2378000).
pub async fn post_bundle(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let bundle_id = str(&req.body, "bundleId")?;
    let request = RequestKey::of(app, &req, "/api/shop/bundle")?;
    let registry = shipped_registry()?;
    let _turn = app.spends.claim(&profile.id).await?;
    buy_bundle_once(app, &profile.id, &registry, &bundle_id, request.as_ref())
        .await?
        .answer()
}
