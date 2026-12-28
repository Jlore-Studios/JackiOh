//! The dev tools (SPEC §14.10, R1300000): a dev account, one `DEV_PROFILE_IDS` lists (`env.rs`) or in
//! end-to-end mode a fixture marked dev (R1310004, `api::e2e::is_e2e_dev`), moves its own economy by
//! hand, named by the token, never a profile id. The server decides (CLAUDE.md rule 7): every route
//! checks the list itself and answers anyone else 403 `forbidden`, writing nothing; the client's
//! `isDev` only shows its panel. Each action is one transaction, every row a ledger row of reason `dev`
//! marked `dev` (§14.10, §14.11, [`DEV_GRANT_REASON`]); a clear is an offsetting row per holding, never
//! a delete.
//!
//! - `POST /api/dev/xp`: XP to a shipping set's track (§14.7), up to `SET_TRACK_LEVELS`; no rewards.
//! - `POST /api/dev/jlore`: Jlore (§14.1).
//! - `POST /api/dev/fill`: every collectable card to `MAX_COPIES`, every cosmetic but each kind's
//!   default, which every account owns with no row (§14.2), a full art on its card (R1313000), and
//!   every collectable card at its top proficiency level (§14.14, R3013001), progress with no ledger.
//! - `POST /api/dev/cosmetics` (R3156001): the fill's cosmetics alone.
//! - `POST /api/dev/clear/:part`: cards, cosmetics, jlore, counters, tracks, or everything; packs,
//!   tokens and quests are no part of any.
//! - `POST /api/dev/bar/:bar` (R1310003): a token bar filled, paying as a pack's duplicates would
//!   (§14.5).
//! - `POST /api/dev/synthetic` (R9898000): the hidden mark on an account made for testing, the one tool
//!   that names another account.
//!
//! The quest tools (§14.9) are `api/quests.rs`'s, behind this same [`dev_caller`]. R3074000: each tool
//! writes its audit row (`api::admin::audit`) in its own transaction, and a grant of XP or Jlore is
//! capped by `DEV_XP_PER_REQUEST_MAX` or `DEV_JLORE_PER_REQUEST_MAX`.

use std::collections::HashSet;
use std::sync::Arc;

use serde_json::{Value, json};

use jackioh_engine::config::MAX_COPIES;
use jackioh_engine::{SetName, set_ships};

use crate::api::admin::audit;
use crate::api::collection::{caller_profile, owned_in};
use crate::api::e2e::is_e2e_dev;
use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, bad_request, json, str};
use crate::app::{App, now_ms};
use crate::config::{
    DEV_JLORE_PER_REQUEST_MAX, DEV_XP_PER_REQUEST_MAX, SET_TRACK_FIRST_LEVEL, SET_TRACK_LEVELS,
};
use crate::cosmetics::{Cosmetic, offered, owns_account_cosmetic};
use crate::db::store::{CollectionEntry, CollectionGrant, FacePatch, Profile, Tx};
use crate::economy::grants::{Writing, counters_of, write_grants};
use crate::economy::proficiency::{top_level, top_level_plays};
use crate::economy::store::{
    CardProficiency, CosmeticGrant, CounterGrant, EconomyReason, JloreGrant, JloreReason, OwnedCosmetics,
    SetTrack, TrackGrant,
};
use crate::username::sign_in_name;
use jackioh_shared::economy::bars::{BarKind, fill_bar as fill_bar_for};
use jackioh_shared::economy::math::level_for_xp;

/// R1300000: `collection_grants.reason` for a dev account's own card grant or clear (migration
/// 0046), which its `collection_grants_dev_check` writes only with the `dev` mark.
pub const DEV_GRANT_REASON: &str = "dev";

/// R1300000: the 403 every dev route answers an account the list does not name.
const DEV_ONLY_MESSAGE: &str = "Only a dev account may use the dev tools.";

/// A grant the store answers `None` to: a sum past what a holding's column holds.
const TOO_MUCH_MESSAGE: &str = "That is more than this account can hold.";

/// R1300000: whether `DEV_PROFILE_IDS` lists `profile`; R1310004: or, in end-to-end mode alone, it
/// is a fixture account marked dev.
pub fn is_dev(app: &App, profile: &Profile) -> bool {
    app.env.dev_profile_ids.contains(&profile.id) || (app.env.e2e && is_e2e_dev(&profile.user_id))
}

/// The caller when it is a dev account, else 403 `forbidden`. Every handler here asks first, as do
/// `api/quests.rs`'s quest tools.
pub(crate) fn dev_caller(app: &App, req: &Req) -> Result<Profile, ApiError> {
    let profile = caller_profile(req)?;
    if !is_dev(app, &profile) {
        return Err(ApiError::new(ApiErrorCode::Forbidden, DEV_ONLY_MESSAGE));
    }
    Ok(profile)
}

/// `body[key]` as a whole number from 1 to `max` (R3074000's cap of one request).
fn amount_of(body: &Value, key: &str, max: i64) -> Result<i64, ApiError> {
    match body.get(key).and_then(Value::as_i64) {
        Some(amount) if (1..=max).contains(&amount) => Ok(amount),
        _ => Err(bad_request(format!(
            "\"{key}\" must be a positive whole number of at most {max}"
        ))),
    }
}

/// §14: the cards a grant may hold: no token, nothing banned (§9.4 L3, L6), nothing only a
/// rule makes (R1857001, R5497000), no set that has not shipped (R1420), in catalog order.
fn collectable_cards(app: &App) -> Vec<&str> {
    app.catalog
        .card_ids
        .iter()
        .filter(|card_id| {
            !app.catalog.is_token(card_id)
                && !app.catalog.is_banned(card_id)
                && !app.catalog.is_rule_made(card_id)
                && app
                    .catalog
                    .defs
                    .get(*card_id)
                    .is_some_and(|def| set_ships(def.set))
        })
        .map(String::as_str)
        .collect()
}

/// `POST /api/dev/xp` with `{ setId, xp }`: 200 `{ track }`, the track after the grant.
pub async fn give_xp(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = dev_caller(app, &req)?;
    let set_id = str(&req.body, "setId")?;
    if !set_id.parse::<SetName>().is_ok_and(set_ships) {
        return Err(bad_request(format!(
            "\"setId\" must name a set that ships (got {})",
            crate::env::quoted(&set_id)
        )));
    }
    let xp = amount_of(&req.body, "xp", DEV_XP_PER_REQUEST_MAX)?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    // [[R1301003]]: the account's economy lock, as every pack opening takes, so a dev grant never
    // reads a track a payout is moving.
    tx.economy_lock_account(&profile.id).await?;
    let (held_xp, held_level) = tx
        .economy_tracks_get(&profile.id)
        .await?
        .into_iter()
        .find(|track| track.set_id == set_id)
        .map_or((0, SET_TRACK_FIRST_LEVEL), |track| (track.xp, track.level));
    let xp_after = held_xp
        .checked_add(xp)
        .ok_or_else(|| bad_request(TOO_MUCH_MESSAGE))?;
    // §14.7: a track has `SET_TRACK_LEVELS` levels; a gift of XP never lowers one.
    let level_after = i64::from(level_for_xp(xp_after).min(SET_TRACK_LEVELS)).max(held_level);
    let grant = TrackGrant {
        profile_id: profile.id.clone(),
        set_id,
        xp,
        levels: level_after - held_level,
        rewards: 0,
        reason: EconomyReason::Dev,
        reference: None,
        dev: true,
        at: now_ms(),
    };
    let set_id = grant.set_id.clone();
    let track: SetTrack = tx
        .economy_tracks_grant(&grant)
        .await?
        .ok_or_else(|| bad_request(TOO_MUCH_MESSAGE))?;
    audit(
        &mut tx,
        &profile.id,
        "POST /api/dev/xp".to_string(),
        json!({ "setId": set_id, "xp": xp }),
        json!({ "xp": held_xp, "level": held_level }),
        json!({ "track": track }),
        grant.at,
    )
    .await?;
    tx.commit().await?;
    log_dev(&profile, "xp", 1);
    Ok(json(200, json!({ "track": track })))
}

/// `POST /api/dev/jlore` with `{ jlore }`: 200 `{ jlore }`, the balance after the grant.
pub async fn give_jlore(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = dev_caller(app, &req)?;
    let delta = amount_of(&req.body, "jlore", DEV_JLORE_PER_REQUEST_MAX)?;
    let at = now_ms();
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let balance = tx
        .economy_jlore_grant(&JloreGrant {
            profile_id: profile.id.clone(),
            delta,
            reason: JloreReason::Dev,
            reference: None,
            dev: true,
            at,
        })
        .await?
        .ok_or_else(|| bad_request(TOO_MUCH_MESSAGE))?;
    audit(
        &mut tx,
        &profile.id,
        "POST /api/dev/jlore".to_string(),
        json!({ "jlore": delta }),
        // The grant read the wallet under its own row lock: the balance before is the one after less
        // the grant, whatever ran beside it.
        json!({ "jlore": balance - delta }),
        json!({ "jlore": balance }),
        at,
    )
    .await?;
    tx.commit().await?;
    log_dev(&profile, "jlore", 1);
    Ok(json(200, json!({ "jlore": balance })))
}

/// `POST /api/dev/fill`: 200 `{ cards, cosmetics }`, the rows written to the collection's ledger
/// and to the cosmetics'. What is owned already is left as it is, so a second fill writes nothing.
pub async fn fill(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = dev_caller(app, &req)?;
    let cosmetics = crate::cosmetics::shipped().map_err(ApiError::internal)?;
    let cards = collectable_cards(app);
    let at = now_ms();
    let max_copies = i64::from(MAX_COPIES);
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    // [[R1301003]]: the lock, as in `give_xp`: quantities are read and written back whole, so a pack
    // opened at once takes its turn and no card it grants is lost.
    tx.economy_lock_account(&profile.id).await?;

    let owned = owned_in(&mut tx, &profile.id).await?;
    let mut quantities: Vec<CollectionEntry> = Vec::new();
    let mut grants: Vec<CollectionGrant> = Vec::new();
    for card_id in &cards {
        let held = owned.get(*card_id).copied().unwrap_or(0);
        if held >= max_copies {
            continue;
        }
        quantities.push(CollectionEntry {
            card_id: card_id.to_string(),
            quantity: max_copies,
        });
        grants.push(dev_card_grant(&profile.id, card_id, max_copies - held, at));
    }
    if !grants.is_empty() {
        tx.collection_upsert_quantities(&profile.id, &quantities).await?;
        tx.collection_append_grants(&grants).await?;
    }

    let cosmetics_written = grant_every_cosmetic(&mut tx, &profile.id, &cards, &cosmetics, at).await?;

    // [[R3013001]]: every collectable card at its top proficiency level, so each stamp is unlocked.
    // Progress, no holding: no ledger row (§14.11), and a card already at the top is left as it is.
    let proficiency = tx.economy_card_proficiency_get(&profile.id).await?;
    let topped: Vec<CardProficiency> = cards
        .iter()
        .filter_map(|card_id| {
            let held = proficiency.iter().find(|row| row.card_id == *card_id);
            let plays = held.map_or(0, |row| row.plays).max(top_level_plays());
            (held.map(|row| (row.plays, row.level)) != Some((plays, top_level()))).then(|| CardProficiency {
                card_id: card_id.to_string(),
                plays,
                level: top_level(),
                stamp: held.and_then(|row| row.stamp),
            })
        })
        .collect();
    tx.economy_card_proficiency_put(&profile.id, &topped, at).await?;

    audit(
        &mut tx,
        &profile.id,
        "POST /api/dev/fill".to_string(),
        json!({}),
        Value::Null,
        json!({ "cards": grants.len(), "cosmetics": cosmetics_written }),
        at,
    )
    .await?;
    tx.commit().await?;
    log_dev(&profile, "fill", grants.len() + cosmetics_written);
    Ok(json(
        200,
        json!({ "cards": grants.len(), "cosmetics": cosmetics_written }),
    ))
}

/// `POST /api/dev/cosmetics` (R3156001): 200 `{ cosmetics }`, the cosmetics' ledger rows written: the
/// fill's cosmetics alone. What is owned already stays, so a second press writes nothing.
pub async fn cosmetics(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = dev_caller(app, &req)?;
    let cosmetics = crate::cosmetics::shipped().map_err(ApiError::internal)?;
    let cards = collectable_cards(app);
    let at = now_ms();
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    // [[R1301003]]: the lock, as the fill takes it.
    tx.economy_lock_account(&profile.id).await?;
    let written = grant_every_cosmetic(&mut tx, &profile.id, &cards, &cosmetics, at).await?;
    audit(
        &mut tx,
        &profile.id,
        "POST /api/dev/cosmetics".to_string(),
        json!({}),
        Value::Null,
        json!({ "cosmetics": written }),
        at,
    )
    .await?;
    tx.commit().await?;
    log_dev(&profile, "cosmetics", written);
    Ok(json(200, json!({ "cosmetics": written })))
}

/// `POST /api/dev/synthetic` (R9898000) with `{ username, synthetic }`: 200 `{ username, synthetic }`, the
/// account marked or cleared; 404 when nobody holds the name. Its audit row alone records it.
pub async fn synthetic(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = dev_caller(app, &req)?;
    let typed = str(&req.body, "username")?;
    let Some(synthetic) = req.body.get("synthetic").and_then(Value::as_bool) else {
        return Err(bad_request("\"synthetic\" must be true or false"));
    };
    let unknown = || ApiError::new(ApiErrorCode::NotFound, "no account has that username");
    let (key, tag) = sign_in_name(&typed).ok_or_else(unknown)?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let named = tx
        .profiles_get_by_username(&key, tag)
        .await?
        .ok_or_else(unknown)?;
    let was = tx
        .profiles_set_synthetic(&named.id, synthetic)
        .await?
        .ok_or_else(unknown)?;
    audit(
        &mut tx,
        &profile.id,
        "POST /api/dev/synthetic".to_string(),
        json!({ "profileId": named.id, "synthetic": synthetic }),
        json!({ "synthetic": was }),
        json!({ "synthetic": synthetic }),
        now_ms(),
    )
    .await?;
    tx.commit().await?;
    log_dev(&profile, "synthetic", 1);
    Ok(json(
        200,
        json!({ "username": named.username(), "synthetic": synthetic }),
    ))
}

/// Every cosmetic of the registry but each kind's default, which every account owns with no row
/// (§14.2), and the Jlorious card back and Starship, which only reaching Jlorious grants (R2755000,
/// R3335003); the Fleet track's rewards among them (R3335002), so a dev account wears each: a per-card
/// cosmetic on every card it is offered (R2725001), a full art on the one card it names (R1313000), a
/// version or an augment on each card its offer takes, an account kind once. Answers the rows written;
/// one owned already writes none. What is held is read once, under the caller's lock (R1301003), and
/// what is missing is written in one batch, in the registry's order, then the catalog's.
async fn grant_every_cosmetic(
    tx: &mut Tx<'_>,
    profile_id: &str,
    cards: &[&str],
    cosmetics: &[Cosmetic],
    at: i64,
) -> Result<usize, ApiError> {
    let owned = tx.economy_cosmetics_get(profile_id).await?;
    // Missing means no row of its own: a starter, a default look or a level below one held is owned by
    // rule, and the fill writes its row all the same.
    let held: HashSet<(Option<&str>, &str)> = rows_of(&owned).collect();
    let mut grants: Vec<CosmeticGrant> = Vec::new();
    for cosmetic in cosmetics
        .iter()
        .filter(|cosmetic| !cosmetic.default && !cosmetic.jlorious)
    {
        let targets: Vec<Option<&str>> = if cosmetic.kind.is_per_card() {
            cards
                .iter()
                .copied()
                .filter(|card| offered(cosmetic, Some(card)))
                .map(Some)
                .collect()
        } else {
            vec![None]
        };
        grants.extend(
            targets
                .into_iter()
                .filter(|card_id| !held.contains(&(*card_id, cosmetic.id.as_str())))
                .map(|card_id| dev_cosmetic_grant(profile_id, card_id, &cosmetic.id, 1, at)),
        );
    }
    if !tx.economy_cosmetics_grant_all(&grants).await? {
        // The account's lock is held: nothing else owned one of these since the read.
        return Err(ApiError::internal("a cosmetic read as missing is owned already"));
    }
    Ok(grants.len())
}

/// The holding rows `owned` lists, each as a grant names it (its card, `None` for the account's, and
/// the cosmetic): the cards', then the account's, in the store's order.
fn rows_of(owned: &OwnedCosmetics) -> impl Iterator<Item = (Option<&str>, &str)> {
    let on_cards = owned
        .cards
        .iter()
        .map(|owned| (Some(owned.card_id.as_str()), owned.cosmetic_id.as_str()));
    let on_account = owned
        .account
        .iter()
        .map(|cosmetic_id| (None, cosmetic_id.as_str()));
    on_cards.chain(on_account)
}

/// What a clear names (§14.10): each holding apart, or all of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Holding {
    Cards,
    Cosmetics,
    Jlore,
    Counters,
    Tracks,
}

impl Holding {
    const ALL: [Holding; 5] = [
        Holding::Cards,
        Holding::Cosmetics,
        Holding::Jlore,
        Holding::Counters,
        Holding::Tracks,
    ];
}

/// The holdings a clear's `:part` names, or `None` for no clear.
fn holdings_of(part: &str) -> Option<&'static [Holding]> {
    Some(match part {
        "cards" => &[Holding::Cards],
        "cosmetics" => &[Holding::Cosmetics],
        "jlore" => &[Holding::Jlore],
        "counters" => &[Holding::Counters],
        "tracks" => &[Holding::Tracks],
        "everything" => &Holding::ALL,
        _ => return None,
    })
}

/// `POST /api/dev/clear/:part`: 200 `{ written }`, the ledger rows the clear wrote; 404 for a part
/// that names no clear.
pub async fn clear(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = dev_caller(app, &req)?;
    let part = req.params.get("part").map(String::as_str).unwrap_or("");
    let Some(holdings) = holdings_of(part) else {
        return Err(ApiError::new(ApiErrorCode::NotFound, "no such clear"));
    };
    let at = now_ms();
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    // [[R1301003]]: the lock, held across every part: each holding is read and offset to 0, so a pack
    // opened or a game paid at once takes its turn and none of its grants is wiped unoffset.
    tx.economy_lock_account(&profile.id).await?;
    let mut written = 0;
    for holding in holdings {
        written += match holding {
            Holding::Cards => clear_cards(&mut tx, &profile.id, at).await?,
            Holding::Cosmetics => clear_cosmetics(&mut tx, &profile.id, at).await?,
            Holding::Jlore => clear_jlore(&mut tx, &profile.id, at).await?,
            Holding::Counters => clear_counters(&mut tx, &profile.id, at).await?,
            Holding::Tracks => clear_tracks(&mut tx, &profile.id, at).await?,
        };
    }
    audit(
        &mut tx,
        &profile.id,
        format!("POST /api/dev/clear/{part}"),
        json!({ "part": part }),
        Value::Null,
        json!({ "written": written }),
        at,
    )
    .await?;
    tx.commit().await?;
    log_dev(&profile, part, written);
    Ok(json(200, json!({ "written": written })))
}

/// `POST /api/dev/bar/:bar` (R1310003): 200 `{ written }`; 404 for a `:bar` naming no bar. Under the
/// account's lock (R1301003) the bar gains what it lacks of its size, the cosmetic bar's its current
/// step's (R2728000), and pays as a pack's duplicates filling it would
/// (`jackioh_shared::economy::bars::fill_bar` decides), every row marked `dev`. A bar already past its
/// size pays every size it holds first, as an opening would, and the fill tops up the rest.
pub async fn fill_bar(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = dev_caller(app, &req)?;
    let bar = req.params.get("bar").map(String::as_str).unwrap_or("");
    let Some(kind) = BarKind::named(bar) else {
        return Err(ApiError::new(ApiErrorCode::NotFound, "no such bar"));
    };
    let at = now_ms();
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    tx.economy_lock_account(&profile.id).await?;
    let fill = fill_bar_for(kind, &counters_of(&tx.economy_counters_get(&profile.id).await?));
    write_grants(
        &mut tx,
        &Writing {
            profile_id: &profile.id,
            reference: &None,
            dev: true,
            at,
        },
        &fill.grants,
        |_| bad_request(TOO_MUCH_MESSAGE),
    )
    .await?;
    let written = fill.grants.len();
    audit(
        &mut tx,
        &profile.id,
        format!("POST /api/dev/bar/{bar}"),
        json!({ "bar": bar }),
        json!({ "held": fill.held }),
        json!({ "held": fill.remainder, "pays": fill.pays, "written": written }),
        at,
    )
    .await?;
    tx.commit().await?;
    log_dev(&profile, bar, written);
    Ok(json(200, json!({ "written": written })))
}

/// Every card owned to 0, each by its offsetting row.
async fn clear_cards(tx: &mut Tx<'_>, profile_id: &str, at: i64) -> Result<usize, ApiError> {
    let owned: Vec<CollectionEntry> = tx
        .collection_get(profile_id)
        .await?
        .into_iter()
        .filter(|entry| entry.quantity > 0)
        .collect();
    if owned.is_empty() {
        return Ok(0);
    }
    let grants: Vec<CollectionGrant> = owned
        .iter()
        .map(|entry| dev_card_grant(profile_id, &entry.card_id, -entry.quantity, at))
        .collect();
    let emptied: Vec<CollectionEntry> = owned
        .into_iter()
        .map(|entry| CollectionEntry {
            card_id: entry.card_id,
            quantity: 0,
        })
        .collect();
    tx.collection_upsert_quantities(profile_id, &emptied).await?;
    tx.collection_append_grants(&grants).await?;
    Ok(grants.len())
}

/// Every cosmetic owned, on a card or on the account, cleared, in one batch.
async fn clear_cosmetics(tx: &mut Tx<'_>, profile_id: &str, at: i64) -> Result<usize, ApiError> {
    let owned = tx.economy_cosmetics_get(profile_id).await?;
    let grants: Vec<CosmeticGrant> = rows_of(&owned)
        .map(|(card_id, cosmetic_id)| dev_cosmetic_grant(profile_id, card_id, cosmetic_id, -1, at))
        .collect();
    if !tx.economy_cosmetics_clear_all(&grants).await? {
        // The account's lock is held: nothing else cleared one of these since the read.
        return Err(ApiError::internal("a cosmetic read as owned is not owned"));
    }
    unpick_unowned_face(tx, profile_id).await?;
    Ok(grants.len())
}

/// R10039001: a profile picture or frame the account no longer owns is unpicked; a starter stays.
async fn unpick_unowned_face(tx: &mut Tx<'_>, profile_id: &str) -> Result<(), ApiError> {
    let held = tx.profiles_get_many(&[profile_id.to_string()]).await?;
    let gone = |pick: &Option<String>| {
        pick.as_ref()
            .is_some_and(|id| !owns_account_cosmetic(id, &[]))
            .then_some(None)
    };
    for profile in &held {
        let patch = FacePatch {
            picture: gone(&profile.picture),
            frame: gone(&profile.frame),
        };
        if patch != FacePatch::default() {
            tx.profiles_set_face(profile_id, &patch).await?;
        }
    }
    Ok(())
}

/// The wallet to 0.
async fn clear_jlore(tx: &mut Tx<'_>, profile_id: &str, at: i64) -> Result<usize, ApiError> {
    let balance = tx.economy_jlore_get(profile_id).await?;
    if balance <= 0 {
        return Ok(0);
    }
    let cleared = tx
        .economy_jlore_grant(&JloreGrant {
            profile_id: profile_id.to_string(),
            delta: -balance,
            reason: JloreReason::Dev,
            reference: None,
            dev: true,
            at,
        })
        .await?;
    Ok(usize::from(cleared.is_some()))
}

/// Every pity counter, bar and cycle (§14.4–§14.6) to 0.
async fn clear_counters(tx: &mut Tx<'_>, profile_id: &str, at: i64) -> Result<usize, ApiError> {
    let mut written = 0;
    for entry in tx.economy_counters_get(profile_id).await? {
        if entry.value <= 0 {
            continue;
        }
        let cleared = tx
            .economy_counters_grant(&CounterGrant {
                profile_id: profile_id.to_string(),
                counter: entry.counter,
                pack: entry.pack,
                delta: -entry.value,
                reason: EconomyReason::Dev,
                reference: None,
                dev: true,
                at,
            })
            .await?;
        written += usize::from(cleared.is_some());
    }
    Ok(written)
}

/// Every track back to its start: its first level, no XP, nothing paid (§14.7).
async fn clear_tracks(tx: &mut Tx<'_>, profile_id: &str, at: i64) -> Result<usize, ApiError> {
    let mut written = 0;
    for track in tx.economy_tracks_get(profile_id).await? {
        let grant = TrackGrant {
            profile_id: profile_id.to_string(),
            set_id: track.set_id,
            xp: -track.xp,
            levels: SET_TRACK_FIRST_LEVEL - track.level,
            rewards: -track.rewards_claimed,
            reason: EconomyReason::Dev,
            reference: None,
            dev: true,
            at,
        };
        if grant.xp == 0 && grant.levels == 0 && grant.rewards == 0 {
            continue;
        }
        let cleared = tx.economy_tracks_grant(&grant).await?;
        written += usize::from(cleared.is_some());
    }
    Ok(written)
}

/// A `collection_grants` row of a dev tool: `delta` copies of `card_id`, reason `dev`, marked.
fn dev_card_grant(profile_id: &str, card_id: &str, delta: i64, at: i64) -> CollectionGrant {
    CollectionGrant {
        profile_id: profile_id.to_string(),
        card_id: card_id.to_string(),
        delta,
        reason: DEV_GRANT_REASON.to_string(),
        dev: true,
        at,
    }
}

/// A `cosmetic_grants` row of a dev tool: `cosmetic_id` owned (+1) or cleared (−1), on `card_id` or
/// on the account.
fn dev_cosmetic_grant(
    profile_id: &str,
    card_id: Option<&str>,
    cosmetic_id: &str,
    delta: i64,
    at: i64,
) -> CosmeticGrant {
    CosmeticGrant {
        profile_id: profile_id.to_string(),
        card_id: card_id.map(str::to_string),
        cosmetic_id: cosmetic_id.to_string(),
        delta,
        reason: EconomyReason::Dev,
        reference: None,
        dev: true,
        at,
    }
}

fn log_dev(profile: &Profile, tool: &str, written: usize) {
    tracing::info!(
        event = "dev.tool",
        "profileId" = %profile.id,
        tool = %tool,
        written,
    );
}
